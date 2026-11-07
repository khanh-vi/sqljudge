'use client';

import * as React from 'react';
import Link from 'next/link';
import { Contest } from '@/types/fulgor';
import { mockContests } from '@/fixtures/contests.fixture';
import { Button } from '@/components/ui/button';
import { Trophy, Clock, ArrowRight, Calendar, History, PlusCircle } from 'lucide-react';

function getContestStatus(contest: Contest): 'live' | 'upcoming' | 'ended' {
  if (contest.id === 101) return 'live';
  if (contest.id === 102) return 'upcoming';
  return 'ended';
}

function ContestCard({ contest }: { contest: Contest }) {
  const status = getContestStatus(contest);
  const isLive = status === 'live';
  const isUpcoming = status === 'upcoming';
  const isEnded = status === 'ended';

  return (
    <div className="rounded-xl border border-slate-200/90 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 shadow-sm dark:shadow-xl flex flex-col justify-between space-y-4 hover:border-[#005baa]/30 dark:hover:border-white/[0.14] transition-all">
      <div className="space-y-3.5">
        {/* Top Badges Row: Status + Rule Type */}
        <div className="flex items-center justify-between gap-2">
          {/* Status Badge */}
          {isLive ? (
            <span className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-emerald-50 dark:bg-emerald-500/10 border border-emerald-200 dark:border-emerald-500/20 text-emerald-700 dark:text-emerald-400 font-mono text-[11px] font-bold">
              <span className="relative flex h-2 w-2">
                <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75" />
                <span className="relative inline-flex rounded-full h-2 w-2 bg-emerald-500" />
              </span>
              Running / Live
            </span>
          ) : isUpcoming ? (
            <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-blue-50 dark:bg-blue-500/10 border border-blue-200 dark:border-blue-500/20 text-[#005baa] dark:text-blue-400 font-mono text-[11px] font-bold">
              <Calendar className="h-3 w-3" />
              Upcoming
            </span>
          ) : (
            <span className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-slate-100 dark:bg-zinc-800 border border-slate-200 dark:border-white/5 text-slate-600 dark:text-zinc-400 font-mono text-[11px]">
              <History className="h-3 w-3" />
              Ended
            </span>
          )}

          {/* Rule Type Badge */}
          <span className="font-mono text-[11px] text-slate-600 dark:text-zinc-400 bg-slate-100 dark:bg-zinc-900 border border-slate-200 dark:border-white/10 px-2 py-0.5 rounded">
            {contest.rule_type === 'icpc' ? 'ICPC (20m Penalty)' : 'IOI (Partial Scoring)'}
          </span>
        </div>

        {/* Title and Clean Narrative Description */}
        <div>
          <h2 className="text-base font-bold text-slate-900 dark:text-zinc-100 font-mono hover:text-[#005baa] dark:hover:text-amber-400 transition-colors">
            <Link href={`/contests/${contest.slug}/standings`}>{contest.title}</Link>
          </h2>
          <p className="text-xs text-slate-600 dark:text-zinc-400 mt-1.5 line-clamp-2 leading-relaxed">
            {contest.description_md}
          </p>
        </div>

        {/* Specs Grid: 3 Metric Columns */}
        <div className="grid grid-cols-3 gap-2 p-2.5 rounded-lg bg-slate-50 dark:bg-zinc-950/60 border border-slate-200/80 dark:border-white/[0.05] font-mono text-center">
          <div className="space-y-0.5">
            <span className="text-[10px] text-slate-500 dark:text-zinc-500 block uppercase">Duration</span>
            <span className="text-xs font-bold text-slate-800 dark:text-zinc-200">
              {contest.rule_type === 'icpc' ? '5h' : '90m'}
            </span>
          </div>
          <div className="space-y-0.5 border-x border-slate-200 dark:border-white/[0.06]">
            <span className="text-[10px] text-slate-500 dark:text-zinc-500 block uppercase">Freeze</span>
            <span className="text-xs font-bold text-[#005baa] dark:text-blue-400">
              {contest.freeze_time ? '30m' : 'None'}
            </span>
          </div>
          <div className="space-y-0.5">
            <span className="text-[10px] text-slate-500 dark:text-zinc-500 block uppercase">Problems</span>
            <span className="text-xs font-bold text-slate-800 dark:text-zinc-200">
              {contest.problems.length}
            </span>
          </div>
        </div>

        {/* Supported Dialects Chips */}
        <div className="flex flex-wrap gap-1.5 items-center">
          <span className="text-[10px] font-mono text-slate-500 dark:text-zinc-500 mr-1">Dialects:</span>
          {contest.allowed_dialects.map((d) => (
            <span
              key={d}
              className="text-[10px] font-mono px-2 py-0.5 rounded bg-slate-100 dark:bg-zinc-800 text-slate-700 dark:text-zinc-300 border border-slate-200/80 dark:border-white/5 uppercase"
            >
              {d === 'mssql' ? 'T-SQL' : d}
            </span>
          ))}
        </div>
      </div>

      {/* Card Action Footer */}
      <div className="pt-3 border-t border-slate-100 dark:border-white/[0.06] flex items-center justify-between">
        <span className="text-xs font-mono text-slate-500 dark:text-zinc-500">
          Starts: {new Date(contest.start_time).toLocaleDateString([], { month: 'short', day: 'numeric' })}
        </span>
        <div className="flex items-center gap-2">
          <Link href={`/contests/${contest.slug}`}>
            <Button size="sm" variant="outline" className="text-xs font-mono h-8 border-slate-200 dark:border-white/10 hover:bg-slate-100 dark:hover:bg-zinc-800 text-slate-700 dark:text-zinc-300">
              Details
            </Button>
          </Link>
          <Link href={`/contests/${contest.slug}/standings`}>
            <Button
              size="sm"
              variant="default"
              className={`text-xs font-mono font-bold h-8 gap-1 ${
                isLive
                  ? 'bg-emerald-600 hover:bg-emerald-500 text-white shadow-xs'
                  : 'bg-[#005baa] hover:bg-[#0047b3] text-white dark:bg-zinc-800 dark:hover:bg-zinc-700 dark:text-zinc-100'
              }`}
            >
              {isLive ? 'Live Arena' : 'Scoreboard'}
              <ArrowRight className="h-3 w-3" />
            </Button>
          </Link>
        </div>
      </div>
    </div>
  );
}

export default function ContestsPage() {
  const [activeTab, setActiveTab] = React.useState<'active' | 'archive'>('active');

  const activeContests = mockContests.filter((c) => c.id === 101 || c.id === 102);
  const archiveContests = mockContests.filter((c) => c.id === 103 || c.id === 104);

  return (
    <div className="space-y-6 font-sans">
      {/* Page Title & Navigation Tabs */}
      <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4 pb-2 border-b border-slate-200/80 dark:border-white/[0.07]">
        <div className="space-y-1">
          <h1 className="text-xl font-bold tracking-tight text-slate-900 dark:text-zinc-100 font-mono">
            Contest Directory
          </h1>
          <p className="text-xs text-slate-600 dark:text-zinc-400 font-sans">
            Competitive SQL examinations and multi-dialect algorithmic championships.
          </p>
        </div>

        {/* Section Tabs & Host Contest Action Button */}
        <div className="flex flex-wrap items-center gap-3">
          <div className="flex items-center bg-slate-100 dark:bg-zinc-900 border border-slate-200 dark:border-white/10 p-0.5 rounded-lg text-xs font-mono">
            <button
              onClick={() => setActiveTab('active')}
              className={`px-3 py-1.5 rounded-md font-semibold transition-all cursor-pointer ${
                activeTab === 'active'
                  ? 'bg-white dark:bg-zinc-800 text-[#005baa] dark:text-zinc-100 shadow-xs border border-slate-200/80 dark:border-white/5 font-bold'
                  : 'text-slate-600 dark:text-zinc-400 hover:text-slate-900 dark:hover:text-zinc-200'
              }`}
            >
              Active & Upcoming ({activeContests.length})
            </button>
            <button
              onClick={() => setActiveTab('archive')}
              className={`px-3 py-1.5 rounded-md font-semibold transition-all cursor-pointer ${
                activeTab === 'archive'
                  ? 'bg-white dark:bg-zinc-800 text-[#005baa] dark:text-zinc-100 shadow-xs border border-slate-200/80 dark:border-white/5 font-bold'
                  : 'text-slate-600 dark:text-zinc-400 hover:text-slate-900 dark:hover:text-zinc-200'
              }`}
            >
              Past Archive ({archiveContests.length})
            </button>
          </div>

          <Link href="/contests/create">
            <Button size="sm" className="h-8 gap-1.5 text-xs font-mono bg-[#005baa] hover:bg-[#0047b3] dark:bg-amber-500 dark:hover:bg-amber-400 text-white dark:text-black font-bold">
              <PlusCircle className="h-3.5 w-3.5" />
              <span>Host Contest</span>
            </Button>
          </Link>
        </div>
      </div>

      {/* Grid of Contest Cards */}
      {activeTab === 'active' ? (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
          {activeContests.map((c) => (
            <ContestCard key={c.id} contest={c} />
          ))}
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
          {archiveContests.map((c) => (
            <ContestCard key={c.id} contest={c} />
          ))}
        </div>
      )}
    </div>
  );
}
