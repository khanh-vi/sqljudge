'use client';

import * as React from 'react';
import Link from 'next/link';
import { Submission, SubmissionVerdict, SqlDialect } from '@/types/fulgor';
import { mockSubmissions } from '@/fixtures/submissions.fixture';
import { Badge } from '@/components/ui/badge';
import { Code2, Filter, User, Radio, RefreshCw, CheckCircle2, XCircle, Clock, ShieldAlert, AlertTriangle } from 'lucide-react';

export default function SubmissionsPage() {
  const [submissions] = React.useState<Submission[]>(mockSubmissions);
  const [selectedVerdict, setSelectedVerdict] = React.useState<string>('all');
  const [selectedDialect, setSelectedDialect] = React.useState<string>('all');
  const [mySubmissionsOnly, setMySubmissionsOnly] = React.useState<boolean>(false);

  const filteredSubmissions = React.useMemo(() => {
    return submissions.filter((s) => {
      if (selectedVerdict !== 'all' && s.verdict !== selectedVerdict) {
        return false;
      }
      if (selectedDialect !== 'all' && s.dialect !== selectedDialect) {
        return false;
      }
      if (mySubmissionsOnly && s.username !== 'sql_ninja') {
        return false;
      }
      return true;
    });
  }, [submissions, selectedVerdict, selectedDialect, mySubmissionsOnly]);

  const getVerdictBadge = (verdict: SubmissionVerdict) => {
    switch (verdict) {
      case 'Accepted':
        return (
          <span className="font-mono text-[10px] font-bold px-2 py-0.5 rounded text-emerald-400 bg-emerald-500/10 border border-emerald-500/20 inline-flex items-center gap-1">
            <CheckCircle2 className="h-3 w-3" />
            Accepted
          </span>
        );
      case 'WrongAnswer':
        return (
          <span className="font-mono text-[10px] font-bold px-2 py-0.5 rounded text-rose-400 bg-rose-500/10 border border-rose-500/20 inline-flex items-center gap-1">
            <XCircle className="h-3 w-3" />
            Wrong Answer
          </span>
        );
      case 'TimeLimitExceeded':
        return (
          <span className="font-mono text-[10px] font-bold px-2 py-0.5 rounded text-amber-400 bg-amber-500/10 border border-amber-500/20 inline-flex items-center gap-1">
            <Clock className="h-3 w-3" />
            Time Limit
          </span>
        );
      case 'SecurityViolation':
        return (
          <span className="font-mono text-[10px] font-bold px-2 py-0.5 rounded text-rose-300 bg-rose-950/60 border border-rose-500/30 inline-flex items-center gap-1">
            <ShieldAlert className="h-3 w-3 text-rose-400" />
            Firewall Block
          </span>
        );
      case 'SyntaxError':
        return (
          <span className="font-mono text-[10px] font-bold px-2 py-0.5 rounded text-zinc-300 bg-zinc-800 border border-white/10 inline-flex items-center gap-1">
            <AlertTriangle className="h-3 w-3 text-amber-400" />
            Syntax Error
          </span>
        );
      default:
        return (
          <span className="font-mono text-[10px] font-bold px-2 py-0.5 rounded text-zinc-400 bg-zinc-800">
            {verdict}
          </span>
        );
    }
  };

  return (
    <div className="space-y-5 font-sans">
      {/* Title & Live Stream Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pb-2 border-b border-white/[0.07]">
        <div className="space-y-0.5">
          <h1 className="text-xl font-bold tracking-tight text-zinc-100 font-mono">
            Global Submissions Feed
          </h1>
          <p className="text-xs text-zinc-400 font-sans">
            Real-time evaluation stream across T-SQL, PostgreSQL, MySQL, and SQLite runners.
          </p>
        </div>

        <div className="flex items-center gap-2 px-3 py-1 rounded-md bg-zinc-900 border border-white/[0.08] text-xs font-mono shrink-0 select-none">
          <Radio className="h-3 w-3 text-emerald-400 animate-pulse" />
          <span className="text-zinc-300 font-semibold">Live Telemetry Active</span>
        </div>
      </div>

      {/* Interactive Filter Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 p-2.5 rounded-lg border border-white/[0.08] bg-zinc-900/40 backdrop-blur-sm">
        <div className="flex flex-wrap items-center gap-2">
          {/* Verdict Filter */}
          <select
            value={selectedVerdict}
            onChange={(e) => setSelectedVerdict(e.target.value)}
            className="h-7 rounded-md border border-white/[0.08] bg-zinc-950 px-2.5 text-xs text-zinc-300 focus:outline-none font-mono cursor-pointer"
          >
            <option value="all">All Verdicts</option>
            <option value="Accepted">Accepted (AC)</option>
            <option value="WrongAnswer">Wrong Answer (WA)</option>
            <option value="TimeLimitExceeded">Time Limit (TLE)</option>
            <option value="SecurityViolation">Security / Firewall Block</option>
            <option value="SyntaxError">Syntax Error</option>
          </select>

          {/* Dialect Filter */}
          <select
            value={selectedDialect}
            onChange={(e) => setSelectedDialect(e.target.value)}
            className="h-7 rounded-md border border-white/[0.08] bg-zinc-950 px-2.5 text-xs text-zinc-300 focus:outline-none font-mono cursor-pointer"
          >
            <option value="all">All Dialects</option>
            <option value="mssql">MS SQL Server (T-SQL)</option>
            <option value="postgres">PostgreSQL</option>
            <option value="mysql">MySQL 8.4</option>
            <option value="sqlite">SQLite 3</option>
          </select>

          {/* My Submissions Only Toggle */}
          <button
            type="button"
            onClick={() => setMySubmissionsOnly(!mySubmissionsOnly)}
            className={`h-7 px-2.5 rounded-md border text-xs font-mono flex items-center gap-1.5 transition-colors cursor-pointer ${
              mySubmissionsOnly
                ? 'bg-amber-500/15 border-amber-500/40 text-amber-300 font-bold'
                : 'border-white/[0.08] bg-zinc-950 text-zinc-400 hover:text-zinc-200'
            }`}
          >
            <User className="h-3 w-3" />
            My Submissions (sql_ninja)
          </button>
        </div>

        <span className="text-xs font-mono text-zinc-500">
          Showing {filteredSubmissions.length} of {submissions.length} executions
        </span>
      </div>

      {/* Submissions Feed Table */}
      <div className="rounded-xl border border-slate-200/90 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm overflow-hidden shadow-sm dark:shadow-2xl">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse font-mono text-xs">
            <thead>
              <tr className="h-10 bg-zinc-900/40 border-b border-white/[0.08] text-zinc-500 uppercase text-[11px] tracking-wider">
                <th className="px-3 py-2 w-16 text-center">ID</th>
                <th className="px-3 py-2 w-32">User</th>
                <th className="px-3 py-2">Problem</th>
                <th className="px-3 py-2 w-24 text-center">Dialect</th>
                <th className="px-3 py-2 w-36 text-center">Verdict</th>
                <th className="px-3 py-2 w-20 text-center">Tests</th>
                <th className="px-3 py-2 w-24 text-center">Runtime</th>
                <th className="px-3 py-2 w-24 text-right pr-4">Time</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/[0.04]">
              {filteredSubmissions.map((s) => (
                <tr
                  key={s.id}
                  className="hover:bg-blue-50/40 dark:hover:bg-zinc-800/30 transition-colors h-12"
                >
                  {/* ID */}
                  <td className="px-3 py-1 text-center text-zinc-500 font-bold">
                    #{s.id}
                  </td>

                  {/* User */}
                  <td className="px-3 py-1 font-semibold text-[13.5px] text-slate-900 dark:text-zinc-200">
                    <span className={s.username === 'sql_ninja' ? 'text-amber-400 font-bold' : ''}>
                      {s.username}
                    </span>
                  </td>

                  {/* Problem */}
                  <td className="px-3 py-1">
                    <Link
                      href={`/workspace/${s.problem_code.toLowerCase()}`}
                      className="hover:underline flex items-center gap-1.5 truncate max-w-md group"
                    >
                      <span className="font-bold text-amber-400/90 group-hover:text-amber-400">
                        {s.problem_code}
                      </span>
                      <span className="text-slate-800 dark:text-zinc-300 group-hover:text-white truncate text-[13.5px] font-medium">
                        {s.problem_title}
                      </span>
                    </Link>
                    {s.error_message && (
                      <span className="block text-[10px] text-rose-400/90 truncate font-mono mt-0.5">
                        {s.error_message}
                      </span>
                    )}
                  </td>

                  {/* Dialect */}
                  <td className="px-3 py-1 text-center uppercase font-bold text-zinc-400">
                    <span className="px-1.5 py-0.5 rounded bg-zinc-950 border border-white/5 text-[10px]">
                      {s.dialect === 'mssql' ? 'T-SQL' : s.dialect}
                    </span>
                  </td>

                  {/* Verdict */}
                  <td className="px-3 py-1 text-center">
                    {getVerdictBadge(s.verdict)}
                  </td>

                  {/* Passed Tests */}
                  <td className="px-3 py-1 text-center text-zinc-400 tabular-nums">
                    {s.passed_test_count}/{s.total_test_count}
                  </td>

                  {/* Runtime */}
                  <td className="px-3 py-1 text-center text-zinc-400 tabular-nums">
                    {s.execution_time_ms ? `${s.execution_time_ms}ms` : '0ms'}
                  </td>

                  {/* Timestamp */}
                  <td className="px-3 py-1 text-right pr-4 text-zinc-500 text-[11px] tabular-nums">
                    {new Date(s.created_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
                  </td>
                </tr>
              ))}

              {filteredSubmissions.length === 0 && (
                <tr>
                  <td colSpan={8} className="p-8 text-center text-zinc-500 font-mono text-xs">
                    No submissions found matching your filter criteria.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
