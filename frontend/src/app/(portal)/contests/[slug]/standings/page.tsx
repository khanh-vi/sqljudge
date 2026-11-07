import { notFound } from 'next/navigation';
import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { LiveScoreboard } from '@/components/portal/LiveScoreboard';
import { Button } from '@/components/ui/button';
import { ArrowLeft, Trophy } from 'lucide-react';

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
    <div className="space-y-6">
      {/* Header Bar */}
      <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Link
              href={`/contests/${contest.slug}`}
              className="text-xs font-mono text-zinc-500 hover:text-zinc-900 dark:hover:text-zinc-200 flex items-center gap-1"
            >
              <ArrowLeft className="h-3.5 w-3.5" />
              Contest Overview
            </Link>
          </div>
          <h1 className="text-xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50 font-mono flex items-center gap-2">
            <Trophy className="h-5 w-5 text-amber-500" />
            {contest.title} • Live Standings
          </h1>
        </div>

        <Link href={`/contests/${contest.slug}`}>
          <Button variant="outline" size="sm" className="text-xs font-mono h-8">
            Problem List
          </Button>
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
