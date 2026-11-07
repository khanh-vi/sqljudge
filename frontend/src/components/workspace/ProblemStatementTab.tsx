'use client';

import * as React from 'react';
import { Problem, SqlDialect } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import {
  FileText,
  AlertCircle,
  HelpCircle,
  BookOpen,
  CheckCircle2,
  Lock,
} from 'lucide-react';

interface ProblemStatementTabProps {
  problem: Problem;
  dialect: SqlDialect;
}

export function ProblemStatementTab({ problem, dialect }: ProblemStatementTabProps) {
  const [showHint, setShowHint] = React.useState(false);
  const [showEditorial, setShowEditorial] = React.useState(false);

  return (
    <div className="h-full overflow-y-auto p-4 space-y-6 text-zinc-300 text-sm">
      {/* Title & Metadata Header */}
      <div className="space-y-3 pb-4 border-b border-zinc-800">
        <div className="flex items-center gap-2">
          <span className="font-mono text-xs font-bold text-zinc-400 bg-zinc-800 px-2 py-0.5 rounded">
            {problem.code}
          </span>
          <h1 className="text-lg font-bold text-zinc-100 tracking-tight">
            {problem.title}
          </h1>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Badge
            variant={
              problem.difficulty === 'easy'
                ? 'success'
                : problem.difficulty === 'medium'
                ? 'warning'
                : 'danger'
            }
            className="capitalize text-xs font-mono"
          >
            {problem.difficulty}
          </Badge>

          <Badge variant="outline" className="font-mono text-xs text-zinc-400 border-zinc-800">
            Mode: {problem.mode.toUpperCase()}
          </Badge>

          <span className="text-xs text-zinc-500 font-mono">
            Time Limit: {problem.time_limit_ms}ms
          </span>

          {problem.strict_order && (
            <Badge variant="warning" className="text-[11px] font-mono">
              ORDER BY Enforced
            </Badge>
          )}
        </div>
      </div>

      {/* Allowed Tables Pill Bar */}
      <div className="space-y-2">
        <span className="text-xs font-mono font-semibold text-zinc-400 uppercase tracking-wider flex items-center gap-1.5">
          <Lock className="h-3.5 w-3.5 text-emerald-400" />
          Allowed Sandbox Tables
        </span>
        <div className="flex flex-wrap gap-1.5">
          {problem.allowed_tables.map((tbl) => (
            <span
              key={tbl}
              className="px-2 py-0.5 rounded bg-zinc-800/80 border border-zinc-700/80 text-emerald-300 text-xs font-mono font-semibold"
            >
              {tbl}
            </span>
          ))}
        </div>
      </div>

      {/* Markdown Problem Statement Content */}
      <div className="prose prose-invert prose-sm max-w-none space-y-4 leading-relaxed">
        <div className="whitespace-pre-line text-zinc-300">
          {problem.statement_md}
        </div>
      </div>

      {/* Dialect-specific Notes */}
      <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-3 space-y-1.5">
        <div className="flex items-center gap-1.5 text-xs font-semibold text-zinc-200">
          <AlertCircle className="h-4 w-4 text-amber-400" />
          Active Dialect: <span className="font-mono uppercase text-amber-400">{dialect}</span>
        </div>
        <p className="text-xs text-zinc-400">
          Submissions are evaluated natively inside {dialect.toUpperCase()} isolated sandboxes.
          {problem.forbidden_ast_keywords.length > 0 && (
            <span className="block mt-1 text-rose-400">
              Forbidden keywords: {problem.forbidden_ast_keywords.join(', ')}
            </span>
          )}
        </p>
      </div>

      {/* Hints & Editorial Accordions */}
      <div className="space-y-3 pt-2">
        {problem.hint_md && (
          <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-3 space-y-2">
            <button
              onClick={() => setShowHint(!showHint)}
              className="flex items-center justify-between w-full text-xs font-medium text-zinc-300 hover:text-white cursor-pointer"
            >
              <span className="flex items-center gap-1.5">
                <HelpCircle className="h-4 w-4 text-blue-400" />
                Problem Hint
              </span>
              <span className="text-zinc-500 font-mono">{showHint ? 'Hide' : 'Show'}</span>
            </button>
            {showHint && (
              <div className="text-xs text-zinc-400 pt-2 border-t border-zinc-800 leading-relaxed font-mono">
                {problem.hint_md}
              </div>
            )}
          </div>
        )}

        {problem.editorial_md && (
          <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-3 space-y-2">
            <button
              onClick={() => setShowEditorial(!showEditorial)}
              className="flex items-center justify-between w-full text-xs font-medium text-zinc-300 hover:text-white cursor-pointer"
            >
              <span className="flex items-center gap-1.5">
                <BookOpen className="h-4 w-4 text-emerald-400" />
                Official Solution & Editorial
              </span>
              <span className="text-zinc-500 font-mono">{showEditorial ? 'Hide' : 'Show'}</span>
            </button>
            {showEditorial && (
              <div className="text-xs text-zinc-300 pt-2 border-t border-zinc-800 whitespace-pre-wrap font-mono leading-relaxed bg-zinc-950 p-3 rounded">
                {problem.editorial_md}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
