import { notFound } from 'next/navigation';
import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { Button } from '@/components/ui/button';
import { Trophy, ArrowRight, Activity, FileText, Clock, Database, Calendar } from 'lucide-react';

interface ContestOverviewPageProps {
  params: Promise<{ slug: string }>;
}

export default async function ContestOverviewPage({ params }: ContestOverviewPageProps) {
  // Comply with Next.js 15 async params
  const { slug } = await params;
  const provider = getDataProvider();
  const contest = await provider.getContestBySlug(slug);

  if (!contest) {
    notFound();
  }

  return (
    <div className="w-full space-y-6 font-sans">
      {/* Unified Contest Sub-Nav Tab Bar */}
      <div className="flex items-center gap-2 border-b border-zinc-200/80 dark:border-white/[0.08] pb-2 font-mono text-xs select-none">
        <Link
          href={`/contests/${contest.slug}`}
          className="px-3.5 py-1.5 rounded-md font-bold bg-blue-50 text-[#005baa] dark:bg-zinc-800 dark:text-zinc-100 border border-blue-200/80 dark:border-white/5 flex items-center gap-1.5 shadow-xs"
        >
          <FileText className="h-3.5 w-3.5" />
          <span>Overview & Problems ({contest.problems.length})</span>
        </Link>
        <Link
          href={`/contests/${contest.slug}/standings`}
          className="px-3.5 py-1.5 rounded-md font-medium text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100 transition-colors flex items-center gap-1.5"
        >
          <Activity className="h-3.5 w-3.5 text-emerald-500" />
          <span>Live Scoreboard</span>
        </Link>
      </div>

      {/* 2-Column Balanced Widescreen Grid (5 cols Info / 7 cols Problems) */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
        {/* Left Column (5 cols): Contest Info & Specs Card */}
        <div className="lg:col-span-5 space-y-4 lg:sticky lg:top-20">
          <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 shadow-xl space-y-4">
            <div className="space-y-1.5">
              <div className="flex items-center gap-2">
                <span className="p-1.5 rounded-lg bg-amber-500/10 border border-amber-500/20 text-amber-500 dark:text-amber-400">
                  <Trophy className="h-5 w-5" />
                </span>
                <h1 className="text-lg font-bold tracking-tight text-zinc-900 dark:text-zinc-100 font-mono">
                  {contest.title}
                </h1>
              </div>
              <div className="flex items-center gap-2 text-xs font-mono text-zinc-500 dark:text-zinc-400">
                <span className="text-emerald-600 dark:text-emerald-400 font-semibold">{contest.rule_type.toUpperCase()} Scoring</span>
                <span>•</span>
                <span>Penalty: {contest.penalty_minutes}m per failed attempt</span>
              </div>
            </div>

            <p className="text-xs text-zinc-600 dark:text-zinc-300 leading-relaxed pt-3 border-t border-zinc-100 dark:border-white/[0.06]">
              {contest.description_md}
            </p>

            {/* Specs Metric Grid */}
            <div className="grid grid-cols-2 gap-2.5 pt-1 font-mono">
              <div className="p-2.5 rounded-lg bg-zinc-50 dark:bg-zinc-950/60 border border-zinc-200 dark:border-white/[0.06] text-center">
                <span className="text-[10px] text-zinc-500 uppercase block">Duration</span>
                <span className="text-xs font-bold text-zinc-800 dark:text-zinc-200">
                  {contest.rule_type === 'icpc' ? '5 Hours' : '90 Minutes'}
                </span>
              </div>
              <div className="p-2.5 rounded-lg bg-zinc-50 dark:bg-zinc-950/60 border border-zinc-200 dark:border-white/[0.06] text-center">
                <span className="text-[10px] text-zinc-500 uppercase block">Freeze Period</span>
                <span className="text-xs font-bold text-blue-600 dark:text-blue-400">
                  {contest.freeze_time ? 'Last 30m' : 'None'}
                </span>
              </div>
              <div className="p-2.5 rounded-lg bg-zinc-50 dark:bg-zinc-950/60 border border-zinc-200 dark:border-white/[0.06] text-center">
                <span className="text-[10px] text-zinc-500 uppercase block">Problems</span>
                <span className="text-xs font-bold text-zinc-800 dark:text-zinc-200">
                  {contest.problems.length} Challenges
                </span>
              </div>
              <div className="p-2.5 rounded-lg bg-zinc-50 dark:bg-zinc-950/60 border border-zinc-200 dark:border-white/[0.06] text-center">
                <span className="text-[10px] text-zinc-500 uppercase block">Penalty</span>
                <span className="text-xs font-bold text-zinc-800 dark:text-zinc-200">
                  {contest.penalty_minutes} min/WA
                </span>
              </div>
            </div>

            {/* Quick Action to Scoreboard */}
            <div className="pt-2">
              <Link href={`/contests/${contest.slug}/standings`}>
                <Button className="w-full gap-2 font-mono text-xs bg-emerald-600 hover:bg-emerald-500 text-white font-bold h-9 shadow-xs">
                  <span>Open Live Scoreboard</span>
                  <ArrowRight className="h-3.5 w-3.5" />
                </Button>
              </Link>
            </div>
          </div>
        </div>

        {/* Right Column (7 cols): Contest Problems List */}
        <div className="lg:col-span-7 space-y-3">
          <div className="flex items-center justify-between pb-1">
            <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-200 font-mono">
              Contest Problem Suite ({contest.problems.length})
            </h2>
            <span className="text-xs font-mono text-zinc-500">
              Select problem to solve
            </span>
          </div>

          <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm overflow-hidden shadow-xl">
            <div className="divide-y divide-zinc-200/60 dark:divide-white/[0.04]">
              {contest.problems.map((prob) => (
                <div
                  key={prob.problem_id}
                  className="p-4 flex items-center justify-between gap-4 hover:bg-zinc-50 dark:hover:bg-zinc-800/30 transition-colors"
                >
                  <div className="flex items-center gap-3">
                    <span className="h-9 w-9 rounded-lg bg-zinc-100 dark:bg-zinc-950 border border-zinc-200 dark:border-white/[0.08] text-amber-600 dark:text-amber-400 font-bold font-mono text-sm flex items-center justify-center shrink-0">
                      {prob.display_label}
                    </span>
                    <div>
                      <Link
                        href={`/workspace/${prob.slug}`}
                        className="font-semibold text-sm text-zinc-900 dark:text-zinc-200 hover:text-[#005baa] dark:hover:text-amber-400 hover:underline transition-colors"
                      >
                        {prob.title}
                      </Link>
                      <span className="text-[11px] text-zinc-500 font-mono block">
                        Score: {prob.points} points • Standard evaluation
                      </span>
                    </div>
                  </div>

                  <Link href={`/workspace/${prob.slug}`}>
                    <Button size="sm" variant="outline" className="text-xs font-mono h-8 border-zinc-200 dark:border-white/10 hover:bg-zinc-100 dark:hover:bg-zinc-800 text-zinc-700 dark:text-zinc-300">
                      Solve {prob.display_label} →
                    </Button>
                  </Link>
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
