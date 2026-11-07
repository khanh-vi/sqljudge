import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Trophy, Clock, ArrowRight, ShieldCheck, Database } from 'lucide-react';

export const metadata = {
  title: 'Contests — SQL Judge Platform',
  description: 'Competitive SQL programming contests and university exams.',
};

export default async function ContestsPage() {
  const provider = getDataProvider();
  const contests = await provider.getContests();

  return (
    <div className="space-y-6">
      <div className="space-y-1">
        <h1 className="text-2xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50 font-mono">
          Contest Directory
        </h1>
        <p className="text-xs text-zinc-500 font-mono">
          Live real-time ICPC and IOI competitive SQL contests with scoreboard freeze.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
        {contests.map((c) => (
          <div
            key={c.id}
            className="rounded-xl border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900/60 shadow-xs flex flex-col justify-between space-y-4"
          >
            <div className="space-y-3">
              <div className="flex items-center justify-between">
                <Badge variant="success" className="font-mono text-[10px] uppercase">
                  {c.rule_type} Scoring
                </Badge>
                <span className="text-xs font-mono text-zinc-400 flex items-center gap-1">
                  <Clock className="h-3.5 w-3.5" />
                  {c.freeze_time ? 'Freeze: 30m' : 'No Freeze'}
                </span>
              </div>

              <div>
                <h2 className="text-lg font-bold text-zinc-900 dark:text-zinc-100 hover:text-emerald-500 transition-colors">
                  <Link href={`/contests/${c.slug}/standings`}>{c.title}</Link>
                </h2>
                <p className="text-xs text-zinc-500 mt-1 line-clamp-3 leading-relaxed">
                  {c.description_md}
                </p>
              </div>

              <div className="flex flex-wrap gap-1.5 pt-2">
                {c.allowed_dialects.map((d) => (
                  <span
                    key={d}
                    className="text-[10px] font-mono px-2 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 text-zinc-600 dark:text-zinc-300 uppercase"
                  >
                    {d === 'mssql' ? 'T-SQL' : d}
                  </span>
                ))}
              </div>
            </div>

            <div className="pt-3 border-t border-zinc-100 dark:border-zinc-800 flex items-center justify-between">
              <span className="text-xs font-mono text-zinc-500">
                {c.problems.length} Problems
              </span>
              <div className="flex items-center gap-2">
                <Link href={`/contests/${c.slug}`}>
                  <Button size="sm" variant="outline" className="text-xs font-mono h-8">
                    Overview
                  </Button>
                </Link>
                <Link href={`/contests/${c.slug}/standings`}>
                  <Button size="sm" variant="default" className="text-xs font-mono h-8 gap-1">
                    Standings
                    <ArrowRight className="h-3 w-3" />
                  </Button>
                </Link>
              </div>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
