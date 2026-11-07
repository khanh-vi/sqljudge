import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { Badge } from '@/components/ui/badge';
import { Code2, Clock, CheckCircle2, XCircle } from 'lucide-react';

export const metadata = {
  title: 'Submissions Feed — SQL Judge Platform',
  description: 'Global real-time submission status and judge execution stream.',
};

export default async function SubmissionsPage() {
  const provider = getDataProvider();
  const submissions = await provider.getSubmissions(25);

  return (
    <div className="space-y-6">
      <div className="space-y-1">
        <h1 className="text-2xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50 font-mono">
          Global Submissions Feed
        </h1>
        <p className="text-xs text-zinc-500 font-mono">
          Live stream of query evaluations across MS SQL Server, PostgreSQL, MySQL, and SQLite sandboxes.
        </p>
      </div>

      <div className="rounded-xl border border-zinc-200 bg-white overflow-hidden dark:border-zinc-800 dark:bg-zinc-900/40 shadow-xs">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse font-mono text-xs">
            <thead>
              <tr className="bg-zinc-100/80 border-b border-zinc-200 text-zinc-600 dark:bg-zinc-900/90 dark:border-zinc-800 dark:text-zinc-400 uppercase text-[11px]">
                <th className="p-3 w-20 text-center">ID</th>
                <th className="p-3 w-32">User</th>
                <th className="p-3">Problem</th>
                <th className="p-3 w-24 text-center">Dialect</th>
                <th className="p-3 w-28 text-center">Verdict</th>
                <th className="p-3 w-24 text-center">Tests</th>
                <th className="p-3 w-24 text-center">Runtime</th>
                <th className="p-3 w-28 text-right pr-4">Timestamp</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-200 dark:divide-zinc-800">
              {submissions.map((s) => (
                <tr
                  key={s.id}
                  className="hover:bg-zinc-50 dark:hover:bg-zinc-800/40 transition-colors"
                >
                  <td className="p-3 text-center text-zinc-500 font-bold">
                    #{s.id}
                  </td>
                  <td className="p-3 font-semibold text-zinc-800 dark:text-zinc-200">
                    {s.username}
                  </td>
                  <td className="p-3">
                    <span className="font-bold mr-2 text-zinc-500">
                      {s.problem_code}
                    </span>
                    <span className="text-zinc-900 dark:text-zinc-100">
                      {s.problem_title}
                    </span>
                  </td>
                  <td className="p-3 text-center uppercase font-bold text-zinc-600 dark:text-zinc-400">
                    {s.dialect === 'mssql' ? 'T-SQL' : s.dialect}
                  </td>
                  <td className="p-3 text-center">
                    <Badge
                      variant={s.verdict === 'Accepted' ? 'success' : 'danger'}
                      className="font-mono text-[10px] py-0 px-2"
                    >
                      {s.verdict === 'Accepted' ? 'Accepted' : 'Wrong Answer'}
                    </Badge>
                  </td>
                  <td className="p-3 text-center text-zinc-500 font-semibold">
                    {s.passed_test_count}/{s.total_test_count}
                  </td>
                  <td className="p-3 text-center text-zinc-500">
                    {s.execution_time_ms ? `${s.execution_time_ms}ms` : '-'}
                  </td>
                  <td className="p-3 text-right pr-4 text-zinc-400 text-[11px]">
                    {new Date(s.created_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
