import { notFound } from 'next/navigation';
import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { Button } from '@/components/ui/button';
import { Trophy, ArrowRight } from 'lucide-react';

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
    <div className="space-y-5 font-sans">
      {/* Contest Header (Linear Bento Island) */}
      <div className="rounded-lg border border-white/[0.07] bg-[#121215] p-5 shadow-xl space-y-3.5">
        <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <Trophy className="h-5 w-5 text-amber-500" />
              <h1 className="text-lg font-bold tracking-tight text-zinc-100 font-mono">
                {contest.title}
              </h1>
            </div>
            <p className="text-xs text-zinc-400 font-mono">
              Rule: {contest.rule_type.toUpperCase()} Scoring • Penalty: {contest.penalty_minutes} min per rejected try
            </p>
          </div>

          <Link href={`/contests/${contest.slug}/standings`}>
            <Button className="gap-2 font-mono text-xs bg-amber-500 hover:bg-amber-400 text-black font-bold h-8">
              Live Scoreboard
              <ArrowRight className="h-3.5 w-3.5" />
            </Button>
          </Link>
        </div>

        <p className="text-xs text-zinc-400 whitespace-pre-line leading-relaxed pt-2.5 border-t border-white/[0.06]">
          {contest.description_md}
        </p>
      </div>

      {/* Contest Problems List */}
      <div className="space-y-2.5">
        <h2 className="text-sm font-bold text-zinc-200 font-mono">
          Contest Problems ({contest.problems.length})
        </h2>

        <div className="rounded-lg border border-white/[0.07] bg-[#121215] overflow-hidden shadow-2xl">
          <div className="divide-y divide-white/[0.04]">
            {contest.problems.map((prob) => (
              <div
                key={prob.problem_id}
                className="p-3.5 flex items-center justify-between gap-4 hover:bg-zinc-800/30 transition-colors"
              >
                <div className="flex items-center gap-3">
                  <span className="h-7 w-7 rounded bg-[#16161a] border border-white/[0.08] text-amber-400 font-bold font-mono text-xs flex items-center justify-center">
                    {prob.display_label}
                  </span>
                  <div>
                    <Link
                      href={`/workspace/${prob.slug}`}
                      className="font-semibold text-xs sm:text-sm text-zinc-200 hover:text-amber-400 hover:underline transition-colors"
                    >
                      {prob.title}
                    </Link>
                    <span className="text-[10px] text-zinc-500 font-mono block">
                      Worth {prob.points} points
                    </span>
                  </div>
                </div>

                <Link href={`/workspace/${prob.slug}`}>
                  <Button size="sm" variant="outline" className="text-xs font-mono h-7 border-white/10 hover:bg-zinc-800 text-zinc-300">
                    Solve {prob.display_label} →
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
