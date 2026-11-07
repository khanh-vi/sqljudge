'use client';

import * as React from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { Problem, Tag } from '@/types/fulgor';
import {
  Search,
  CheckCircle2,
  Minus,
} from 'lucide-react';

interface ProblemTableProps {
  initialProblems: Problem[];
  tags: Tag[];
}

export function ProblemTable({ initialProblems, tags }: ProblemTableProps) {
  const router = useRouter();
  const [search, setSearch] = React.useState('');
  const [selectedDifficulty, setSelectedDifficulty] = React.useState<string>('all');
  const [selectedTag, setSelectedTag] = React.useState<string>('all');
  const [solvedOnly, setSolvedOnly] = React.useState<boolean>(false);

  const filteredProblems = React.useMemo(() => {
    return initialProblems.filter((p) => {
      if (selectedDifficulty !== 'all' && p.difficulty !== selectedDifficulty) {
        return false;
      }
      if (selectedTag !== 'all' && !p.tags.some((t) => t.slug === selectedTag)) {
        return false;
      }
      if (solvedOnly && !p.is_solved) {
        return false;
      }
      if (search.trim()) {
        const q = search.toLowerCase();
        const matchTitle = p.title.toLowerCase().includes(q);
        const matchCode = p.code.toLowerCase().includes(q);
        const matchTag = p.tags.some((t) => t.name.toLowerCase().includes(q));
        if (!matchTitle && !matchCode && !matchTag) return false;
      }
      return true;
    });
  }, [initialProblems, search, selectedDifficulty, selectedTag, solvedOnly]);

  return (
    <div className="space-y-4 font-sans">
      {/* 1. Sleek Horizontal Scrollable Filter Bar */}
      <div className="flex items-center gap-1.5 overflow-x-auto pb-1 scrollbar-none select-none">
        <button
          type="button"
          onClick={() => setSelectedTag('all')}
          className={`text-xs py-1 px-3 rounded-full border transition-all whitespace-nowrap cursor-pointer font-mono ${
            selectedTag === 'all'
              ? 'border-[#005baa] bg-[#005baa] text-white dark:border-white/20 dark:bg-zinc-100 dark:text-zinc-900 font-bold shadow-xs'
              : 'border-slate-200 dark:border-white/5 bg-white dark:bg-zinc-900 text-slate-600 dark:text-zinc-400 hover:text-slate-900 dark:hover:text-white hover:border-slate-300 dark:hover:border-white/20'
          }`}
        >
          All Skills <span className="text-[10px] opacity-75">({initialProblems.length})</span>
        </button>
        {tags.map((t) => {
          const count = initialProblems.filter((p) => p.tags.some((tag) => tag.id === t.id)).length;
          const isSelected = selectedTag === t.slug;
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => setSelectedTag(isSelected ? 'all' : t.slug)}
              className={`text-xs py-1 px-3 rounded-full border transition-all whitespace-nowrap cursor-pointer font-mono ${
                isSelected
                  ? 'border-[#005baa] bg-blue-50 text-[#005baa] dark:border-amber-500/40 dark:bg-amber-500/20 dark:text-amber-300 font-bold'
                  : 'border-slate-200 dark:border-white/5 bg-white dark:bg-zinc-900 text-slate-600 dark:text-zinc-400 hover:text-slate-900 dark:hover:text-white hover:border-slate-300 dark:hover:border-white/20'
              }`}
            >
              {t.name} <span className="text-[10px] opacity-75">({count})</span>
            </button>
          );
        })}
      </div>

      {/* 2. Search and Dropdown Controls */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-2.5 p-2.5 rounded-lg border border-slate-200/90 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm shadow-xs">
        <div className="relative flex-1">
          <Search className="absolute left-3 top-2 h-3.5 w-3.5 text-slate-400 dark:text-zinc-500" />
          <input
            type="text"
            placeholder="Search problems by code, title, or skill..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-slate-200 dark:border-white/[0.08] bg-slate-50 dark:bg-zinc-950 pl-9 pr-3 py-1 text-xs text-slate-900 dark:text-zinc-200 placeholder-slate-400 dark:placeholder-zinc-500 focus:outline-none focus:border-[#005baa] dark:focus:border-amber-500/50 font-mono transition-colors"
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {/* Difficulty Dropdown */}
          <select
            value={selectedDifficulty}
            onChange={(e) => setSelectedDifficulty(e.target.value)}
            className="h-7 rounded-md border border-slate-200 dark:border-white/[0.08] bg-slate-50 dark:bg-zinc-950 px-2 text-xs text-slate-700 dark:text-zinc-300 focus:outline-none font-mono cursor-pointer"
          >
            <option value="all">All Difficulties</option>
            <option value="easy">Easy</option>
            <option value="medium">Medium</option>
            <option value="hard">Hard</option>
          </select>

          {/* Solved Filter Toggle */}
          <button
            type="button"
            onClick={() => setSolvedOnly(!solvedOnly)}
            className={`h-7 px-2.5 rounded-md border text-xs font-mono flex items-center gap-1.5 transition-colors cursor-pointer ${
              solvedOnly
                ? 'bg-emerald-50 text-emerald-700 border-emerald-200 dark:bg-emerald-500/15 dark:border-emerald-500/40 dark:text-emerald-400 font-bold'
                : 'border-slate-200 dark:border-white/[0.08] bg-slate-50 dark:bg-zinc-950 text-slate-600 dark:text-zinc-400 hover:text-slate-900 dark:hover:text-zinc-200'
            }`}
          >
            <CheckCircle2 className="h-3 w-3" />
            Solved Only
          </button>
        </div>
      </div>

      {/* 3. Problem Table (Linear / LeetCode Style with Clickable Rows) */}
      <div className="rounded-xl border border-slate-200/90 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm overflow-hidden shadow-xs dark:shadow-2xl">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse text-xs">
            <thead>
              <tr className="h-10 text-[11px] font-mono uppercase tracking-wider text-slate-500 dark:text-zinc-500 bg-slate-50 dark:bg-zinc-900/30 border-b border-slate-200 dark:border-white/[0.08]">
                <th className="px-3 py-2 w-10 text-center">Status</th>
                <th className="px-3 py-2 w-24">Code</th>
                <th className="px-3 py-2">Title & Skills</th>
                <th className="px-3 py-2 w-28 text-center">Difficulty</th>
                <th className="px-3 py-2 w-36 text-center">Acceptance</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100 dark:divide-white/[0.04]">
              {filteredProblems.map((p) => {
                const passRate =
                  p.submission_count > 0
                    ? Math.round((p.accepted_count / p.submission_count) * 100)
                    : 0;

                const visibleTags = p.tags.slice(0, 2);
                const remainingTagCount = p.tags.length - 2;

                return (
                  <tr
                    key={p.id}
                    onClick={() => router.push(`/workspace/${p.slug}`)}
                    className="h-12 hover:bg-blue-50/40 dark:hover:bg-zinc-800/40 transition-colors cursor-pointer group"
                    title={`Click to solve ${p.title}`}
                  >
                    {/* Status Column */}
                    <td className="px-3 py-1 text-center">
                      {p.is_solved ? (
                        <CheckCircle2 className="h-4 w-4 text-emerald-500 dark:text-emerald-400 inline-block" />
                      ) : (
                        <Minus className="h-3.5 w-3.5 text-slate-300 dark:text-zinc-700 inline-block" />
                      )}
                    </td>

                    {/* Problem Code */}
                    <td className="px-3 py-1 font-mono font-bold text-[#005baa] dark:text-amber-400 text-xs">
                      {p.code}
                    </td>

                    {/* Title with hover underline & Simplified Skill Tags */}
                    <td className="px-3 py-1">
                      <div className="flex items-center gap-2 flex-wrap">
                        <Link
                          href={`/workspace/${p.slug}`}
                          onClick={(e) => e.stopPropagation()}
                          className="font-medium text-[13.5px] text-slate-800 dark:text-zinc-200 group-hover:text-[#005baa] dark:group-hover:text-amber-400 group-hover:underline transition-colors truncate max-w-sm"
                        >
                          {p.title}
                        </Link>
                        <div className="hidden sm:flex items-center gap-1">
                          {visibleTags.map((t) => (
                            <span
                              key={t.id}
                              className="text-[11px] px-2 py-0.5 rounded-md bg-slate-100 dark:bg-zinc-800/80 text-slate-600 dark:text-zinc-300 border border-slate-200 dark:border-white/5 font-mono"
                            >
                              {t.name}
                            </span>
                          ))}
                          {remainingTagCount > 0 && (
                            <span className="text-[10px] px-1.5 py-0.2 rounded bg-slate-100 dark:bg-zinc-800 text-slate-500 dark:text-zinc-400 font-mono">
                              +{remainingTagCount}
                            </span>
                          )}
                        </div>
                      </div>
                    </td>

                    {/* Difficulty Badge */}
                    <td className="px-3 py-1 text-center">
                      <span
                        className={`font-mono text-[11px] font-bold px-2.5 py-0.5 rounded uppercase ${
                          p.difficulty === 'easy'
                            ? 'text-emerald-700 bg-emerald-50 dark:text-emerald-400 dark:bg-emerald-500/10'
                            : p.difficulty === 'medium'
                            ? 'text-amber-700 bg-amber-50 dark:text-amber-400 dark:bg-amber-500/10'
                            : 'text-rose-700 bg-rose-50 dark:text-rose-400 dark:bg-rose-500/10'
                        }`}
                      >
                        {p.difficulty}
                      </span>
                    </td>

                    {/* Minimal Acceptance Bar with ultra-thin progress bar */}
                    <td className="px-3 py-1 text-center font-mono text-[11px]">
                      <div className="flex items-center justify-center gap-2">
                        <span className="font-semibold text-slate-700 dark:text-zinc-300 w-8 text-right tabular-nums">
                          {passRate}%
                        </span>
                        <div className="w-14 h-1 bg-slate-200 dark:bg-zinc-800 rounded-full overflow-hidden">
                          <div
                            className={`h-full rounded-full ${
                              passRate > 60
                                ? 'bg-emerald-500'
                                : passRate > 35
                                ? 'bg-amber-500'
                                : 'bg-rose-500'
                            }`}
                            style={{ width: `${passRate}%` }}
                          />
                        </div>
                      </div>
                    </td>
                  </tr>
                );
              })}

              {filteredProblems.length === 0 && (
                <tr>
                  <td colSpan={5} className="p-8 text-center text-slate-500 dark:text-zinc-500 font-mono text-xs">
                    No problems match your current search or filters.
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
