import { notFound } from 'next/navigation';
import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Trophy, Clock, Database, ArrowRight, ShieldCheck } from 'lucide-react';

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
    <div className="space-y-6">
      {/* Contest Header */}
      <div className="rounded-xl border border-zinc-200 bg-white p-6 dark:border-zinc-800 dark:bg-zinc-900/60 shadow-xs space-y-4">
        <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <Trophy className="h-5 w-5 text-amber-500" />
              <h1 className="text-xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50 font-mono">
                {contest.title}
              </h1>
            </div>
            <p className="text-xs text-zinc-500 font-mono">
              Rule: {contest.rule_type.toUpperCase()} Scoring • Penalty: {contest.penalty_minutes} min per rejected try
            </p>
          </div>

          <Link href={`/contests/${contest.slug}/standings`}>
            <Button className="gap-2 font-mono text-xs">
              View Live Standings
              <ArrowRight className="h-3.5 w-3.5" />
            </Button>
          </Link>
        </div>

        <p className="text-xs text-zinc-600 dark:text-zinc-400 whitespace-pre-line leading-relaxed pt-2 border-t border-zinc-100 dark:border-zinc-800">
          {contest.description_md}
        </p>
      </div>

      {/* Contest Problems List */}
      <div className="space-y-3">
        <h2 className="text-base font-bold text-zinc-900 dark:text-zinc-100 font-mono">
          Contest Problems
        </h2>

        <div className="rounded-xl border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900/40 overflow-hidden shadow-xs">
          <div className="divide-y divide-zinc-200 dark:divide-zinc-800">
            {contest.problems.map((prob) => (
              <div
                key={prob.problem_id}
                className="p-4 flex items-center justify-between gap-4 hover:bg-zinc-50 dark:hover:bg-zinc-800/40 transition-colors"
              >
                <div className="flex items-center gap-3">
                  <span className="h-8 w-8 rounded-lg bg-zinc-100 dark:bg-zinc-800 text-zinc-800 dark:text-zinc-200 font-bold font-mono text-sm flex items-center justify-center border border-zinc-200 dark:border-zinc-700">
                    {prob.display_label}
                  </span>
                  <div>
                    <Link
                      href={`/workspace/${prob.slug}`}
                      className="font-semibold text-sm text-zinc-900 dark:text-zinc-100 hover:text-emerald-500 hover:underline"
                    >
                      {prob.title}
                    </Link>
                    <span className="text-[11px] text-zinc-500 font-mono block">
                      Worth {prob.points} points
                    </span>
                  </div>
                </div>

                <Link href={`/workspace/${prob.slug}`}>
                  <Button size="sm" variant="outline" className="text-xs font-mono h-8">
                    Solve {prob.display_label}
                  </Button>
                </Link>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
