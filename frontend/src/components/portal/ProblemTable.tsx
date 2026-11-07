'use client';

import * as React from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { Problem, Tag } from '@/types/fulgor';
import {
  Search,
  CheckCircle2,
  Minus,
  Sparkles,
  Database,
  Flame,
  Check,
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

  const solvedCount = initialProblems.filter((p) => p.is_solved).length;

  return (
    <div className="space-y-5 font-sans">
      {/* 1. Sleek Metric Tiles (JetBrains Mono for Numbers) */}
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-3.5">
        <div className="bg-zinc-900/40 border border-white/[0.08] rounded-xl p-4 backdrop-blur-sm space-y-1">
          <span className="text-[11px] font-mono text-zinc-500 uppercase tracking-wider block">Total Problems</span>
          <span className="text-2xl font-bold font-mono text-zinc-100 tabular-nums">
            {initialProblems.length}
          </span>
        </div>
        <div className="bg-zinc-900/40 border border-white/[0.08] rounded-xl p-4 backdrop-blur-sm space-y-1">
          <span className="text-[11px] font-mono text-emerald-500 uppercase tracking-wider block">Solved</span>
          <span className="text-2xl font-bold font-mono text-emerald-400 tabular-nums">
            {solvedCount} <span className="text-xs text-zinc-500 font-normal">/ {initialProblems.length}</span>
          </span>
        </div>
        <div className="bg-zinc-900/40 border border-white/[0.08] rounded-xl p-4 backdrop-blur-sm space-y-1">
          <span className="text-[11px] font-mono text-amber-500 uppercase tracking-wider block">Dialects</span>
          <span className="text-2xl font-bold font-mono text-amber-400 tabular-nums">
            4 <span className="text-xs text-zinc-500 font-normal">Engines</span>
          </span>
        </div>
        <div className="bg-zinc-900/40 border border-white/[0.08] rounded-xl p-4 backdrop-blur-sm space-y-1">
          <span className="text-[11px] font-mono text-blue-400 uppercase tracking-wider block">Grading Speed</span>
          <span className="text-2xl font-bold font-mono text-zinc-100 tabular-nums">
            &lt; 2ms <span className="text-xs text-zinc-500 font-normal">SIMD</span>
          </span>
        </div>
      </div>

      {/* 2. Sleek Horizontal Scrollable Filter Bar */}
      <div className="flex items-center gap-1.5 overflow-x-auto pb-1 scrollbar-none select-none">
        <button
          type="button"
          onClick={() => setSelectedTag('all')}
          className={`text-xs py-1 px-3 rounded-full border transition-all whitespace-nowrap cursor-pointer font-mono ${
            selectedTag === 'all'
              ? 'border-white/20 bg-zinc-100 text-zinc-900 font-bold shadow-xs'
              : 'border-white/5 bg-zinc-900 text-zinc-400 hover:text-white hover:border-white/20'
          }`}
        >
          All Skills <span className="text-[10px] opacity-70">({initialProblems.length})</span>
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
                  ? 'border-amber-500/40 bg-amber-500/20 text-amber-300 font-bold'
                  : 'border-white/5 bg-zinc-900 text-zinc-400 hover:text-white hover:border-white/20'
              }`}
            >
              {t.name} <span className="text-[10px] opacity-70">({count})</span>
            </button>
          );
        })}
      </div>

      {/* 3. Search and Dropdown Controls */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-2.5 p-2.5 rounded-lg border border-white/[0.08] bg-zinc-900/40 backdrop-blur-sm">
        <div className="relative flex-1">
          <Search className="absolute left-3 top-2 h-3.5 w-3.5 text-zinc-500" />
          <input
            type="text"
            placeholder="Search problems by code, title, or skill..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-white/[0.08] bg-zinc-950 pl-9 pr-3 py-1 text-xs text-zinc-200 placeholder-zinc-500 focus:outline-none focus:border-amber-500/50 font-mono transition-colors"
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {/* Difficulty Dropdown */}
          <select
            value={selectedDifficulty}
            onChange={(e) => setSelectedDifficulty(e.target.value)}
            className="h-7 rounded-md border border-white/[0.08] bg-zinc-950 px-2 text-xs text-zinc-300 focus:outline-none font-mono cursor-pointer"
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
                ? 'bg-emerald-500/15 border-emerald-500/40 text-emerald-400 font-bold'
                : 'border-white/[0.08] bg-zinc-950 text-zinc-400 hover:text-zinc-200'
            }`}
          >
            <CheckCircle2 className="h-3 w-3" />
            Solved Only
          </button>
        </div>
      </div>

      {/* 4. Problem Table (Linear / LeetCode Style with Clickable Rows) */}
      <div className="rounded-xl border border-white/[0.08] bg-zinc-900/40 backdrop-blur-sm overflow-hidden shadow-2xl">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse text-xs">
            <thead>
              <tr className="h-10 text-[11px] font-mono uppercase tracking-wider text-zinc-500 bg-zinc-900/30 border-b border-white/[0.08]">
                <th className="px-3 py-2 w-10 text-center">Status</th>
                <th className="px-3 py-2 w-24">Code</th>
                <th className="px-3 py-2">Title & Skills</th>
                <th className="px-3 py-2 w-28 text-center">Difficulty</th>
                <th className="px-3 py-2 w-36 text-center">Acceptance</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/[0.04]">
              {filteredProblems.map((p) => {
                const passRate =
                  p.submission_count > 0
                    ? Math.round((p.accepted_count / p.submission_count) * 100)
                    : 0;

                // Max 2 primary tags, collapse the rest into +N
                const visibleTags = p.tags.slice(0, 2);
                const remainingTagCount = p.tags.length - 2;

                return (
                  <tr
                    key={p.id}
                    onClick={() => router.push(`/workspace/${p.slug}`)}
                    className="h-11 hover:bg-zinc-800/40 transition-colors cursor-pointer group"
                    title={`Click to solve ${p.title}`}
                  >
                    {/* Status Column */}
                    <td className="px-3 py-1 text-center">
                      {p.is_solved ? (
                        <CheckCircle2 className="h-4 w-4 text-emerald-400 inline-block" />
                      ) : (
                        <Minus className="h-3.5 w-3.5 text-zinc-700 inline-block" />
                      )}
                    </td>

                    {/* Problem Code */}
                    <td className="px-3 py-1 font-mono font-bold text-amber-400 text-xs">
                      {p.code}
                    </td>

                    {/* Title with hover underline & Simplified Skill Tags */}
                    <td className="px-3 py-1">
                      <div className="flex items-center gap-2 flex-wrap">
                        <Link
                          href={`/workspace/${p.slug}`}
                          onClick={(e) => e.stopPropagation()}
                          className="font-medium text-zinc-200 group-hover:text-amber-400 group-hover:underline transition-colors truncate max-w-sm"
                        >
                          {p.title}
                        </Link>
                        <div className="hidden sm:flex items-center gap-1">
                          {visibleTags.map((t) => (
                            <span
                              key={t.id}
                              className="text-[11px] px-2 py-0.5 rounded-md bg-zinc-800/80 text-zinc-300 border border-white/5 font-mono"
                            >
                              {t.name}
                            </span>
                          ))}
                          {remainingTagCount > 0 && (
                            <span className="text-[10px] px-1.5 py-0.2 rounded bg-zinc-800 text-zinc-400 font-mono">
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
                            ? 'text-emerald-400 bg-emerald-500/10'
                            : p.difficulty === 'medium'
                            ? 'text-amber-400 bg-amber-500/10'
                            : 'text-rose-400 bg-rose-500/10'
                        }`}
                      >
                        {p.difficulty}
                      </span>
                    </td>

                    {/* Minimal Acceptance Bar with ultra-thin progress bar */}
                    <td className="px-3 py-1 text-center font-mono text-[11px]">
                      <div className="flex items-center justify-center gap-2">
                        <span className="font-semibold text-zinc-300 w-8 text-right tabular-nums">
                          {passRate}%
                        </span>
                        <div className="w-14 h-1 bg-zinc-800 rounded-full overflow-hidden">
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
                  <td colSpan={5} className="p-8 text-center text-zinc-500 font-mono text-xs">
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
