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

  return (
    <div className="space-y-6">
      {/* Page Heading */}
      <div className="space-y-1">
        <h1 className="text-2xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50 font-mono">
          SQL Problem Bank
        </h1>
        <p className="text-xs text-zinc-500 font-mono">
          Showing {problems.length} problems across JOIN, GROUP BY / HAVING, CTEs, Window Functions, and Relational Division.
        </p>
      </div>

      {/* Filterable Table */}
      <ProblemTable initialProblems={problems} tags={mockTags} />
    </div>
  );
}
