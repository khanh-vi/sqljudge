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
    <div className="space-y-5 font-sans">
      {/* Header Bar */}
      <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Link
              href={`/contests/${contest.slug}`}
              className="text-xs font-mono text-zinc-400 hover:text-zinc-100 flex items-center gap-1 transition-colors"
            >
              <ArrowLeft className="h-3 w-3" />
              Contest Overview
            </Link>
          </div>
          <h1 className="text-lg font-bold tracking-tight text-zinc-100 font-mono flex items-center gap-2">
            <Trophy className="h-4 w-4 text-amber-500" />
            <span>{contest.title}</span>
            <span className="text-zinc-500 font-normal">• Live Scoreboard</span>
          </h1>
        </div>

        <Link href={`/contests/${contest.slug}`}>
          <Button variant="outline" size="sm" className="text-xs font-mono h-7 border-white/10 hover:bg-zinc-800 text-zinc-300">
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
