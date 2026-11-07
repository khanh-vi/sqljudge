'use client';

import * as React from 'react';
import Link from 'next/link';
import { Problem, Tag } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useExperiment } from '@/services/ab-testing';
import {
  Search,
  CheckCircle2,
  ArrowRight,
  Sparkles,
  Check,
  X,
  Code2,
} from 'lucide-react';

interface ProblemTableProps {
  initialProblems: Problem[];
  tags: Tag[];
}

export function ProblemTable({ initialProblems, tags }: ProblemTableProps) {
  const [search, setSearch] = React.useState('');
  const [selectedDifficulty, setSelectedDifficulty] = React.useState<string>('all');
  const [selectedTag, setSelectedTag] = React.useState<string>('all');
  const [solvedOnly, setSolvedOnly] = React.useState<boolean>(false);

  // A/B test variant for table density
  const { variant: densityVariant } = useExperiment('portal-density');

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
    <div className="space-y-4">
      {/* Overview Statistics Strip (LeetCode / VNOI Style) */}
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
        <div className="p-3 rounded-xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900/60 shadow-xs">
          <span className="text-[10px] uppercase font-mono font-bold text-zinc-400 block">Total Problems</span>
          <span className="text-xl font-bold font-mono text-zinc-900 dark:text-zinc-50">
            {initialProblems.length}
          </span>
        </div>
        <div className="p-3 rounded-xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900/60 shadow-xs">
          <span className="text-[10px] uppercase font-mono font-bold text-emerald-500 block">Solved</span>
          <span className="text-xl font-bold font-mono text-emerald-500">
            {solvedCount} / {initialProblems.length}
          </span>
        </div>
        <div className="p-3 rounded-xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900/60 shadow-xs">
          <span className="text-[10px] uppercase font-mono font-bold text-amber-500 block">Dialects Supported</span>
          <span className="text-xl font-bold font-mono text-zinc-900 dark:text-zinc-50">
            4 <span className="text-xs font-normal text-zinc-500">MSSQL, PG, MySQL, SQLite</span>
          </span>
        </div>
        <div className="p-3 rounded-xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900/60 shadow-xs">
          <span className="text-[10px] uppercase font-mono font-bold text-blue-500 block">Compiler Core</span>
          <span className="text-xl font-bold font-mono text-zinc-900 dark:text-zinc-50">
            Fulgor <span className="text-xs font-normal text-zinc-500">&lt;2ms Diff</span>
          </span>
        </div>
      </div>

      {/* Interactive Tag Cloud Bar (LeetCode Style) */}
      <div className="p-3 rounded-xl border border-zinc-200 dark:border-zinc-800 bg-white dark:bg-zinc-900/40 shadow-xs space-y-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-mono font-semibold text-zinc-500 uppercase tracking-wider">
            Filter by SQL Skill
          </span>
          {selectedTag !== 'all' && (
            <button
              onClick={() => setSelectedTag('all')}
              className="text-[11px] font-mono text-zinc-400 hover:text-zinc-100 flex items-center gap-1 cursor-pointer"
            >
              <X className="h-3 w-3" />
              Clear tag filter
            </button>
          )}
        </div>

        <div className="flex flex-wrap gap-1.5">
          <button
            type="button"
            onClick={() => setSelectedTag('all')}
            className={`px-2.5 py-1 rounded-lg text-xs font-mono transition-all cursor-pointer ${
              selectedTag === 'all'
                ? 'bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900 font-bold shadow-xs'
                : 'bg-zinc-100 text-zinc-600 hover:bg-zinc-200 dark:bg-zinc-800 dark:text-zinc-400 dark:hover:bg-zinc-700'
            }`}
          >
            All Skills ({initialProblems.length})
          </button>
          {tags.map((t) => {
            const count = initialProblems.filter((p) => p.tags.some((tag) => tag.id === t.id)).length;
            const isSelected = selectedTag === t.slug;
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => setSelectedTag(isSelected ? 'all' : t.slug)}
                className={`px-2.5 py-1 rounded-lg text-xs font-mono transition-all flex items-center gap-1.5 cursor-pointer ${
                  isSelected
                    ? 'bg-emerald-600 text-white font-bold shadow-xs'
                    : 'bg-zinc-100 text-zinc-600 hover:bg-zinc-200 dark:bg-zinc-800/80 dark:text-zinc-300 dark:hover:bg-zinc-700/80 border border-zinc-200/60 dark:border-zinc-700/50'
                }`}
              >
                <span>{t.name}</span>
                <span className="text-[10px] opacity-75">({count})</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Search & Quick Controls Bar */}
      <div className="flex flex-col md:flex-row items-stretch md:items-center justify-between gap-3 p-3 rounded-xl border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900/60 shadow-xs">
        <div className="relative flex-1">
          <Search className="absolute left-3 top-2.5 h-4 w-4 text-zinc-400" />
          <input
            type="text"
            placeholder="Search problems by title, code (e.g. QLGV01), or keyword..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-lg border border-zinc-200 bg-zinc-50 pl-9 pr-4 py-1.5 text-xs text-zinc-900 placeholder-zinc-500 focus:outline-none focus:border-zinc-400 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-100 dark:placeholder-zinc-500 font-mono"
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {/* Difficulty Dropdown */}
          <select
            value={selectedDifficulty}
            onChange={(e) => setSelectedDifficulty(e.target.value)}
            className="h-8 rounded-lg border border-zinc-200 bg-white px-2.5 text-xs text-zinc-700 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300 focus:outline-none font-mono cursor-pointer"
          >
            <option value="all">All Difficulties</option>
            <option value="easy">Easy</option>
            <option value="medium">Medium</option>
            <option value="hard">Hard</option>
          </select>

          {/* Solved Only Filter */}
          <button
            type="button"
            onClick={() => setSolvedOnly(!solvedOnly)}
            className={`h-8 px-3 rounded-lg border text-xs font-mono flex items-center gap-1.5 transition-all cursor-pointer ${
              solvedOnly
                ? 'bg-emerald-500/10 border-emerald-500/40 text-emerald-600 dark:text-emerald-400 font-bold'
                : 'border-zinc-200 bg-white text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-400'
            }`}
          >
            <CheckCircle2 className="h-3.5 w-3.5" />
            Solved Only
          </button>
        </div>
      </div>

      {/* Problemset High-Density Table */}
      <div className="rounded-xl border border-zinc-200 bg-white overflow-hidden dark:border-zinc-800 dark:bg-zinc-900/40 shadow-xs">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse font-sans text-xs">
            <thead>
              <tr className="bg-zinc-100/80 border-b border-zinc-200 text-zinc-600 dark:bg-zinc-900/90 dark:border-zinc-800 dark:text-zinc-400 font-mono uppercase text-[11px]">
                <th className="p-3 w-12 text-center">Status</th>
                <th className="p-3 w-28">Code</th>
                <th className="p-3">Problem Title & Skills</th>
                <th className="p-3 w-28 text-center">Difficulty</th>
                <th className="p-3 w-36 text-center">Acceptance</th>
                <th className="p-3 w-24 text-right pr-4">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-200 dark:divide-zinc-800/80">
              {filteredProblems.map((p) => {
                const passRate =
                  p.submission_count > 0
                    ? Math.round((p.accepted_count / p.submission_count) * 100)
                    : 0;

                return (
                  <tr
                    key={p.id}
                    className="hover:bg-zinc-50 dark:hover:bg-zinc-800/40 transition-colors group"
                  >
                    {/* Solved Status */}
                    <td className="p-3 text-center">
                      {p.is_solved ? (
                        <CheckCircle2 className="h-4 w-4 text-emerald-500 inline-block" />
                      ) : (
                        <span className="h-2 w-2 rounded-full bg-zinc-300 dark:bg-zinc-700 inline-block" />
                      )}
                    </td>

                    {/* Problem Code */}
                    <td className="p-3 font-mono font-bold text-zinc-700 dark:text-zinc-300">
                      <span className="px-1.5 py-0.5 rounded bg-zinc-100 dark:bg-zinc-800 border border-zinc-200 dark:border-zinc-700/60 text-[11px]">
                        {p.code}
                      </span>
                    </td>

                    {/* Title & Tags */}
                    <td className="p-3 space-y-1.5">
                      <Link
                        href={`/workspace/${p.slug}`}
                        className="font-bold text-zinc-900 dark:text-zinc-100 hover:text-emerald-600 dark:hover:text-emerald-400 hover:underline block text-sm"
                      >
                        {p.title}
                      </Link>
                      <div className="flex flex-wrap gap-1.5 items-center">
                        {p.tags.map((t) => (
                          <span
                            key={t.id}
                            className="text-[10px] px-2 py-0.5 rounded-full bg-zinc-100 text-zinc-600 dark:bg-zinc-800/80 dark:text-zinc-400 font-mono border border-zinc-200/50 dark:border-zinc-700/40"
                          >
                            {t.name}
                          </span>
                        ))}
                      </div>
                    </td>

                    {/* Difficulty */}
                    <td className="p-3 text-center">
                      <Badge
                        variant={
                          p.difficulty === 'easy'
                            ? 'success'
                            : p.difficulty === 'medium'
                            ? 'warning'
                            : 'danger'
                        }
                        className="capitalize font-mono text-[10px] py-0.5 px-2.5 font-bold"
                      >
                        {p.difficulty}
                      </Badge>
                    </td>

                    {/* Acceptance with Progress Bar (LeetCode Style) */}
                    <td className="p-3 text-center font-mono text-zinc-500 text-xs">
                      <div className="flex items-center justify-center gap-2">
                        <span className="font-bold text-zinc-800 dark:text-zinc-200 w-9 text-right">
                          {passRate}%
                        </span>
                        <div className="w-16 h-1.5 bg-zinc-200 dark:bg-zinc-800 rounded-full overflow-hidden">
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
                      <span className="text-[10px] text-zinc-400 block mt-0.5">
                        ({p.accepted_count}/{p.submission_count})
                      </span>
                    </td>

                    {/* Action */}
                    <td className="p-3 text-right pr-4">
                      <Link href={`/workspace/${p.slug}`}>
                        <Button
                          size="sm"
                          variant="outline"
                          className="h-8 text-xs font-mono font-bold border-zinc-300 dark:border-zinc-700 hover:bg-emerald-600 hover:text-white hover:border-emerald-600 transition-all gap-1"
                        >
                          Solve
                          <ArrowRight className="h-3 w-3" />
                        </Button>
                      </Link>
                    </td>
                  </tr>
                );
              })}

              {filteredProblems.length === 0 && (
                <tr>
                  <td colSpan={6} className="p-12 text-center text-zinc-500 font-mono text-xs">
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
