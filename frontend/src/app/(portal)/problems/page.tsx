import { getDataProvider } from '@/services/data-provider';
import { ProblemTable } from '@/components/portal/ProblemTable';
import { mockTags } from '@/fixtures/problems.fixture';

export const metadata = {
  title: 'Problemset — SQL Judge Platform',
  description: 'Curated university database and competitive SQL programming problems.',
};

export default async function ProblemsPage() {
  const provider = getDataProvider();
  const problems = await provider.getProblems();
  const solvedCount = problems.filter((p) => p.is_solved).length;

  return (
    <div className="space-y-5 font-sans">
      {/* Header with Compact Horizontal Telemetry Strip */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-2 border-b border-slate-200/80 dark:border-white/[0.07]">
        <div className="space-y-0.5">
          <h1 className="text-xl font-bold tracking-tight text-slate-900 dark:text-zinc-100 font-mono">
            SQL Problem Bank
          </h1>
          <p className="text-xs text-slate-600 dark:text-zinc-400 font-sans">
            Curated challenges covering JOIN, GROUP BY / HAVING, CTEs, Window Functions, and Relational Division.
          </p>
        </div>

        {/* Compact Single-Line Horizontal Telemetry Strip */}
        <div className="flex items-center gap-3 bg-white dark:bg-zinc-900/60 border border-slate-200 dark:border-white/[0.08] px-3.5 py-1.5 rounded-lg text-xs font-mono shrink-0 select-none shadow-xs">
          <div>
            <span className="text-slate-500 dark:text-zinc-500 mr-1.5">Total:</span>
            <span className="text-slate-900 dark:text-zinc-100 font-bold">{problems.length}</span>
          </div>
          <span className="text-slate-300 dark:text-zinc-700">•</span>
          <div>
            <span className="text-slate-500 dark:text-zinc-500 mr-1.5">Solved:</span>
            <span className="text-emerald-600 dark:text-emerald-400 font-bold">{solvedCount}</span>
          </div>
          <span className="text-slate-300 dark:text-zinc-700">•</span>
          <div>
            <span className="text-slate-500 dark:text-zinc-500 mr-1.5">Dialects:</span>
            <span className="text-[#005baa] dark:text-amber-400 font-bold">4</span>
          </div>
          <span className="text-slate-300 dark:text-zinc-700">•</span>
          <div>
            <span className="text-slate-500 dark:text-zinc-500 mr-1.5">Diff:</span>
            <span className="text-slate-800 dark:text-zinc-200 font-bold">&lt;2ms</span>
          </div>
        </div>
      </div>

      {/* Problem Table */}
      <ProblemTable initialProblems={problems} tags={mockTags} />
    </div>
  );
}
