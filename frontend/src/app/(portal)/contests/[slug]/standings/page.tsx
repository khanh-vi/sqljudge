import { notFound } from 'next/navigation';
import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { LiveScoreboard } from '@/components/portal/LiveScoreboard';
import { Button } from '@/components/ui/button';
import { ArrowLeft, Trophy, FileText, Activity } from 'lucide-react';

interface StandingsPageProps {
  params: Promise<{ slug: string }>;
}

export default async function StandingsPage({ params }: StandingsPageProps) {
  // Comply with Next.js 15 async params
  const { slug } = await params;
  const provider = getDataProvider();

  const contest = await provider.getContestBySlug(slug);
  if (!contest) {
    notFound();
  }

  const standings = await provider.getContestStandings(slug);

  return (
    <div className="space-y-6 font-sans">
      {/* Unified Contest Sub-Nav Tab Bar */}
      <div className="flex items-center gap-2 border-b border-zinc-200/80 dark:border-white/[0.08] pb-2 font-mono text-xs select-none">
        <Link
          href={`/contests/${contest.slug}`}
          className="px-3.5 py-1.5 rounded-md font-medium text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100 transition-colors flex items-center gap-1.5"
        >
          <FileText className="h-3.5 w-3.5" />
          <span>Overview & Problems ({contest.problems.length})</span>
        </Link>
        <Link
          href={`/contests/${contest.slug}/standings`}
          className="px-3.5 py-1.5 rounded-md font-bold bg-blue-50 text-[#005baa] dark:bg-zinc-800 dark:text-zinc-100 border border-blue-200/80 dark:border-white/5 flex items-center gap-1.5 shadow-xs"
        >
          <Activity className="h-3.5 w-3.5 text-emerald-500" />
          <span>Live Scoreboard</span>
        </Link>
      </div>

      {/* Live Scoreboard Component */}
      <LiveScoreboard
        contest={contest}
        initialStandings={standings}
        isFrozen={Boolean(contest.freeze_time)}
      />
    </div>
  );
}
