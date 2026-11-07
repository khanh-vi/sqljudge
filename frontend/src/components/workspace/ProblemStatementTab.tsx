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
  Code2,
  Copy,
  Check,
} from 'lucide-react';

interface ProblemStatementTabProps {
  problem: Problem;
  dialect: SqlDialect;
}

export function ProblemStatementTab({ problem, dialect }: ProblemStatementTabProps) {
  const [showHint, setShowHint] = React.useState(false);
  const [showEditorial, setShowEditorial] = React.useState(false);
  const [copied, setCopied] = React.useState(false);

  const handleCopyCode = () => {
    navigator.clipboard.writeText(problem.statement_md);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  return (
    <div className="h-full overflow-y-auto p-4 space-y-5 text-zinc-300 text-sm font-sans">
      {/* Title & Metadata Header (LeetCode Style) */}
      <div className="space-y-3 pb-4 border-b border-zinc-800">
        <div className="flex items-start justify-between gap-2">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <span className="font-mono text-xs font-bold text-zinc-400 bg-zinc-900 border border-zinc-800 px-2 py-0.5 rounded">
                {problem.code}
              </span>
              <h1 className="text-base font-bold text-zinc-100 tracking-tight">
                {problem.title}
              </h1>
            </div>
          </div>
          <button
            type="button"
            onClick={handleCopyCode}
            className="p-1 rounded text-zinc-500 hover:text-zinc-200 hover:bg-zinc-800 cursor-pointer"
            title="Copy problem statement"
          >
            {copied ? <Check className="h-3.5 w-3.5 text-emerald-400" /> : <Copy className="h-3.5 w-3.5" />}
          </button>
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
            className="capitalize text-xs font-mono font-bold py-0.5 px-2"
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
            <Badge variant="warning" className="text-[11px] font-mono font-semibold">
              ORDER BY Required
            </Badge>
          )}
        </div>
      </div>

      {/* Allowed Sandbox Tables Strip */}
      <div className="space-y-1.5 p-3 rounded-lg border border-zinc-800/80 bg-zinc-900/40">
        <span className="text-[11px] font-mono font-bold text-zinc-400 uppercase tracking-wider flex items-center gap-1.5">
          <Lock className="h-3 w-3 text-emerald-400" />
          Allowed Sandbox Tables
        </span>
        <div className="flex flex-wrap gap-1.5 pt-1">
          {problem.allowed_tables.map((tbl) => (
            <span
              key={tbl}
              className="px-2 py-0.5 rounded bg-zinc-800 border border-zinc-700/80 text-emerald-400 text-xs font-mono font-bold"
            >
              {tbl}
            </span>
          ))}
        </div>
      </div>

      {/* Markdown Problem Statement Content */}
      <div className="prose prose-invert prose-sm max-w-none space-y-3 leading-relaxed text-zinc-300">
        <div className="whitespace-pre-line text-zinc-300 text-xs sm:text-sm font-sans leading-normal">
          {problem.statement_md}
        </div>
      </div>

      {/* Active Dialect Warning / Notes Box */}
      <div className="rounded-lg border border-zinc-800 bg-zinc-900/60 p-3 space-y-1">
        <div className="flex items-center gap-1.5 text-xs font-semibold text-zinc-200">
          <AlertCircle className="h-3.5 w-3.5 text-amber-400" />
          <span>Active Dialect:</span>
          <span className="font-mono uppercase text-amber-400 font-bold">{dialect}</span>
        </div>
        <p className="text-xs text-zinc-400">
          Query execution is verified natively in isolated {dialect.toUpperCase()} runner containers.
          {problem.forbidden_ast_keywords.length > 0 && (
            <span className="block mt-1 text-rose-400 font-mono">
              Banned AST tokens: {problem.forbidden_ast_keywords.join(', ')}
            </span>
          )}
        </p>
      </div>

      {/* Hints & Solution Editorial */}
      <div className="space-y-2 pt-1">
        {problem.hint_md && (
          <div className="rounded-lg border border-zinc-800 bg-zinc-900/40 p-3 space-y-2">
            <button
              onClick={() => setShowHint(!showHint)}
              className="flex items-center justify-between w-full text-xs font-semibold text-zinc-300 hover:text-white cursor-pointer"
            >
              <span className="flex items-center gap-1.5 font-mono">
                <HelpCircle className="h-3.5 w-3.5 text-blue-400" />
                Problem Hint
              </span>
              <span className="text-zinc-500 font-mono text-[11px]">{showHint ? 'Hide' : 'Reveal'}</span>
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
              className="flex items-center justify-between w-full text-xs font-semibold text-zinc-300 hover:text-white cursor-pointer"
            >
              <span className="flex items-center gap-1.5 font-mono">
                <BookOpen className="h-3.5 w-3.5 text-emerald-400" />
                Official Editorial & Solution
              </span>
              <span className="text-zinc-500 font-mono text-[11px]">{showEditorial ? 'Hide' : 'Reveal'}</span>
            </button>
            {showEditorial && (
              <div className="text-xs text-zinc-300 pt-2 border-t border-zinc-800 whitespace-pre-wrap font-mono leading-relaxed bg-zinc-950 p-3 rounded-lg border border-zinc-800">
                {problem.editorial_md}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
