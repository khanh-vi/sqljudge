import { getDataProvider } from '@/services/data-provider';
import { Badge } from '@/components/ui/badge';
import { Code2 } from 'lucide-react';

export const metadata = {
  title: 'Submissions Feed — SQL Judge Platform',
  description: 'Global real-time submission status and judge execution stream.',
};

export default async function SubmissionsPage() {
  const provider = getDataProvider();
  const submissions = await provider.getSubmissions(25);

  return (
    <div className="space-y-5 font-sans">
      <div className="space-y-1">
        <h1 className="text-xl font-bold tracking-tight text-zinc-100 font-mono">
          Global Submissions Feed
        </h1>
        <p className="text-xs text-zinc-400 font-mono">
          Live stream of query evaluations across MS SQL Server, PostgreSQL, MySQL, and SQLite sandboxes.
        </p>
      </div>

      <div className="rounded-lg border border-white/[0.07] bg-[#121215] overflow-hidden shadow-2xl">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse font-mono text-xs">
            <thead>
              <tr className="bg-[#16161a] border-b border-white/[0.08] text-zinc-400 uppercase text-[11px]">
                <th className="p-2.5 w-20 text-center">ID</th>
                <th className="p-2.5 w-32">User</th>
                <th className="p-2.5">Problem</th>
                <th className="p-2.5 w-24 text-center">Dialect</th>
                <th className="p-2.5 w-28 text-center">Verdict</th>
                <th className="p-2.5 w-24 text-center">Tests</th>
                <th className="p-2.5 w-24 text-center">Runtime</th>
                <th className="p-2.5 w-28 text-right pr-4">Timestamp</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/[0.04]">
              {submissions.map((s) => (
                <tr
                  key={s.id}
                  className="hover:bg-zinc-800/30 transition-colors h-10"
                >
                  <td className="p-2.5 text-center text-zinc-500 font-bold">
                    #{s.id}
                  </td>
                  <td className="p-2.5 font-semibold text-zinc-200">
                    {s.username}
                  </td>
                  <td className="p-2.5">
                    <span className="font-bold mr-2 text-amber-400">
                      {s.problem_code}
                    </span>
                    <span className="text-zinc-300">
                      {s.problem_title}
                    </span>
                  </td>
                  <td className="p-2.5 text-center uppercase font-bold text-zinc-400">
                    {s.dialect === 'mssql' ? 'T-SQL' : s.dialect}
                  </td>
                  <td className="p-2.5 text-center">
                    <span
                      className={`font-mono text-[10px] font-bold px-2 py-0.5 rounded uppercase ${
                        s.verdict === 'Accepted'
                          ? 'text-emerald-400 bg-emerald-500/10'
                          : 'text-rose-400 bg-rose-500/10'
                      }`}
                    >
                      {s.verdict === 'Accepted' ? 'Accepted' : 'Wrong Answer'}
                    </span>
                  </td>
                  <td className="p-2.5 text-center text-zinc-400 font-semibold">
                    {s.passed_test_count}/{s.total_test_count}
                  </td>
                  <td className="p-2.5 text-center text-zinc-500">
                    {s.execution_time_ms ? `${s.execution_time_ms}ms` : '-'}
                  </td>
                  <td className="p-2.5 text-right pr-4 text-zinc-500 text-[11px]">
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
