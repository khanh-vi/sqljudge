'use client';

import * as React from 'react';
import { Problem, SqlDialect } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import {
  HelpCircle,
  BookOpen,
  Copy,
  Check,
} from 'lucide-react';

interface ProblemStatementTabProps {
  problem: Problem;
  dialect: SqlDialect;
}

function parseMarkdownStatement(content: string) {
  const lines = content.split('\n');
  const elements: React.ReactNode[] = [];

  let inList = false;
  let listItems: React.ReactNode[] = [];

  const flushList = () => {
    if (inList && listItems.length > 0) {
      elements.push(
        <ul key={`list-${elements.length}`} className="space-y-1 my-2 pl-4 list-disc list-outside text-zinc-300">
          {listItems}
        </ul>
      );
      listItems = [];
      inList = false;
    }
  };

  const parseInline = (text: string): React.ReactNode[] => {
    const parts: React.ReactNode[] = [];
    const regex = /(`[^`]+`|\*\*[^*]+\*\*)/g;
    let lastIndex = 0;
    let match;

    while ((match = regex.exec(text)) !== null) {
      if (match.index > lastIndex) {
        parts.push(text.slice(lastIndex, match.index));
      }
      const token = match[0];
      if (token.startsWith('`') && token.endsWith('`')) {
        parts.push(
          <code
            key={match.index}
            className="font-mono text-xs px-1.5 py-0.5 rounded bg-zinc-800 text-amber-300 border border-white/[0.08]"
          >
            {token.slice(1, -1)}
          </code>
        );
      } else if (token.startsWith('**') && token.endsWith('**')) {
        parts.push(
          <strong key={match.index} className="font-semibold text-zinc-100">
            {token.slice(2, -2)}
          </strong>
        );
      }
      lastIndex = regex.lastIndex;
    }

    if (lastIndex < text.length) {
      parts.push(text.slice(lastIndex));
    }

    return parts;
  };

  lines.forEach((rawLine, idx) => {
    const line = rawLine.trim();

    if (line.startsWith('### ')) {
      flushList();
      elements.push(
        <h3
          key={`h-${idx}`}
          className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400 mt-5 mb-2 font-mono"
        >
          {line.replace('### ', '')}
        </h3>
      );
    } else if (line.startsWith('- ') || line.startsWith('* ')) {
      inList = true;
      listItems.push(
        <li key={`li-${idx}`} className="leading-relaxed text-zinc-300 text-xs sm:text-sm">
          {parseInline(line.slice(2))}
        </li>
      );
    } else if (/^\d+\.\s/.test(line)) {
      flushList();
      elements.push(
        <div key={`p-${idx}`} className="flex items-start gap-2 my-1 text-zinc-300 text-xs sm:text-sm leading-relaxed">
          <span className="font-mono text-xs text-amber-400 font-bold shrink-0">{line.match(/^\d+\./)?.[0]}</span>
          <div>{parseInline(line.replace(/^\d+\.\s*/, ''))}</div>
        </div>
      );
    } else if (line.length > 0) {
      flushList();
      elements.push(
        <p key={`p-${idx}`} className="leading-relaxed text-zinc-300 text-xs sm:text-sm my-1.5">
          {parseInline(line)}
        </p>
      );
    } else {
      flushList();
    }
  });

  flushList();
  return elements;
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
    <div className="h-full overflow-y-auto p-4 space-y-4 text-zinc-300 text-sm font-sans">
      {/* Title & Metadata Header */}
      <div className="space-y-2.5 pb-3 border-b border-white/[0.07]">
        <div className="flex items-start justify-between gap-2">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <span className="font-mono text-xs font-bold text-amber-400 bg-zinc-900 border border-white/10 px-2 py-0.5 rounded">
                {problem.code}
              </span>
              <h1 className="text-base font-bold text-zinc-100 tracking-tight font-sans">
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

        {/* Badges Row */}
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

          <Badge variant="outline" className="font-mono text-xs text-zinc-400 border-white/[0.08]">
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

        {/* Single Compact Inline Metadata Bar (No Box-in-Box Clutter) */}
        <div className="text-xs font-mono text-zinc-400 flex flex-wrap items-center gap-2 pt-2 border-t border-white/[0.06]">
          <span className="text-zinc-500">Allowed:</span>
          <span className="text-amber-300 font-semibold">{problem.allowed_tables.join(', ')}</span>
          <span className="text-zinc-600">•</span>
          <span className="text-zinc-500">Banned AST:</span>
          <span className={problem.forbidden_ast_keywords.length > 0 ? 'text-rose-400 font-medium' : 'text-zinc-400'}>
            {problem.forbidden_ast_keywords.length > 0 ? problem.forbidden_ast_keywords.join(', ') : 'None'}
          </span>
          <span className="text-zinc-600">•</span>
          <span className="uppercase text-zinc-400">{dialect} Sandbox</span>
        </div>
      </div>

      {/* Rendered Markdown Problem Statement (No raw syntax) */}
      <div className="space-y-1">
        {parseMarkdownStatement(problem.statement_md)}
      </div>

      {/* Hints & Solution Editorial */}
      <div className="space-y-2 pt-3 border-t border-white/[0.06]">
        {problem.hint_md && (
          <div className="rounded-lg border border-white/[0.07] bg-zinc-900/40 p-3 space-y-2">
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
              <div className="text-xs text-zinc-400 pt-2 border-t border-white/[0.06] leading-relaxed font-mono">
                {problem.hint_md}
              </div>
            )}
          </div>
        )}

        {problem.editorial_md && (
          <div className="rounded-lg border border-white/[0.07] bg-zinc-900/40 p-3 space-y-2">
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
              <div className="text-xs text-zinc-300 pt-2 border-t border-white/[0.06] whitespace-pre-wrap font-mono leading-relaxed bg-[#09090b] p-3 rounded-md border border-white/[0.06]">
                {problem.editorial_md}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
