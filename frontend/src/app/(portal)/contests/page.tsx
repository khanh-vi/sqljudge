import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Trophy, Clock, ArrowRight } from 'lucide-react';

export const metadata = {
  title: 'Contests — SQL Judge Platform',
  description: 'Competitive SQL programming contests and university exams.',
};

export default async function ContestsPage() {
  const provider = getDataProvider();
  const contests = await provider.getContests();

  return (
    <div className="space-y-5 font-sans">
      <div className="space-y-1">
        <h1 className="text-xl font-bold tracking-tight text-zinc-100 font-mono">
          Contest Directory
        </h1>
        <p className="text-xs text-zinc-400 font-mono">
          Live real-time ICPC and IOI competitive SQL contests with scoreboard freeze.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {contests.map((c) => (
          <div
            key={c.id}
            className="rounded-lg border border-white/[0.07] bg-[#121215] p-4 shadow-xl flex flex-col justify-between space-y-4"
          >
            <div className="space-y-2.5">
              <div className="flex items-center justify-between">
                <span className="font-mono text-[10px] font-bold uppercase text-emerald-400 bg-emerald-500/10 px-2 py-0.5 rounded">
                  {c.rule_type} Format
                </span>
                <span className="text-xs font-mono text-zinc-400 flex items-center gap-1">
                  <Clock className="h-3 w-3 text-zinc-500" />
                  {c.freeze_time ? 'Freeze: 30m' : 'No Freeze'}
                </span>
              </div>

              <div>
                <h2 className="text-base font-bold text-zinc-100 hover:text-amber-400 transition-colors font-mono">
                  <Link href={`/contests/${c.slug}/standings`}>{c.title}</Link>
                </h2>
                <p className="text-xs text-zinc-400 mt-1 line-clamp-3 leading-relaxed">
                  {c.description_md}
                </p>
              </div>

              <div className="flex flex-wrap gap-1.5 pt-1">
                {c.allowed_dialects.map((d) => (
                  <span
                    key={d}
                    className="text-[10px] font-mono px-2 py-0.5 rounded bg-zinc-800 text-zinc-400 uppercase border border-white/5"
                  >
                    {d === 'mssql' ? 'T-SQL' : d}
                  </span>
                ))}
              </div>
            </div>

            <div className="pt-3 border-t border-white/[0.06] flex items-center justify-between">
              <span className="text-xs font-mono text-zinc-500">
                {c.problems.length} Problems
              </span>
              <div className="flex items-center gap-2">
                <Link href={`/contests/${c.slug}`}>
                  <Button size="sm" variant="outline" className="text-xs font-mono h-7 border-white/10 hover:bg-zinc-800 text-zinc-300">
                    Overview
                  </Button>
                </Link>
                <Link href={`/contests/${c.slug}/standings`}>
                  <Button size="sm" variant="default" className="text-xs font-mono font-bold h-7 gap-1 bg-amber-500 hover:bg-amber-400 text-black">
                    Scoreboard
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
