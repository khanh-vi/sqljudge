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
    <div className="space-y-5 font-sans">
      <div className="space-y-1">
        <h1 className="text-xl font-bold tracking-tight text-zinc-100 font-mono">
          SQL Problem Bank
        </h1>
        <p className="text-xs text-zinc-400 font-mono">
          Showing {problems.length} problems across JOIN, GROUP BY / HAVING, CTEs, Window Functions, and Relational Division.
        </p>
      </div>

      <ProblemTable initialProblems={problems} tags={mockTags} />
    </div>
  );
}
