'use client';

import * as React from 'react';
import Link from 'next/link';
import { Problem, Tag, ProblemDifficulty } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useExperiment } from '@/services/ab-testing';
import {
  Search,
  CheckCircle2,
  SlidersHorizontal,
  ArrowUpDown,
  Filter,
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

  const isCompact = densityVariant === 'compact';

  return (
    <div className="space-y-4">
      {/* Filtering Bar */}
      <div className="flex flex-col md:flex-row items-stretch md:items-center justify-between gap-3 p-3 rounded-xl border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900/60 shadow-xs">
        {/* Search Input */}
        <div className="relative flex-1">
          <Search className="absolute left-3 top-2.5 h-4 w-4 text-zinc-400" />
          <input
            type="text"
            placeholder="Search problems by name, code (e.g. QLGV01), or skill tag..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-zinc-200 bg-zinc-50 pl-9 pr-4 py-1.5 text-xs text-zinc-900 placeholder-zinc-500 focus:outline-none focus:border-zinc-400 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-100 dark:placeholder-zinc-500 font-mono"
          />
        </div>

        {/* Filters Row */}
        <div className="flex flex-wrap items-center gap-2">
          {/* Difficulty Dropdown */}
          <select
            value={selectedDifficulty}
            onChange={(e) => setSelectedDifficulty(e.target.value)}
            className="h-8 rounded-md border border-zinc-200 bg-white px-2.5 text-xs text-zinc-700 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300 focus:outline-none font-mono cursor-pointer"
          >
            <option value="all">All Difficulties</option>
            <option value="easy">Easy</option>
            <option value="medium">Medium</option>
            <option value="hard">Hard</option>
          </select>

          {/* Skill Tag Dropdown */}
          <select
            value={selectedTag}
            onChange={(e) => setSelectedTag(e.target.value)}
            className="h-8 rounded-md border border-zinc-200 bg-white px-2.5 text-xs text-zinc-700 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300 focus:outline-none font-mono cursor-pointer"
          >
            <option value="all">All Skill Tags</option>
            {tags.map((t) => (
              <option key={t.id} value={t.slug}>
                {t.name}
              </option>
            ))}
          </select>

          {/* Solved Filter Toggle */}
          <button
            type="button"
            onClick={() => setSolvedOnly(!solvedOnly)}
            className={`h-8 px-2.5 rounded-md border text-xs font-mono flex items-center gap-1.5 transition-colors cursor-pointer ${
              solvedOnly
                ? 'bg-emerald-500/10 border-emerald-500/30 text-emerald-600 dark:text-emerald-400 font-bold'
                : 'border-zinc-200 bg-white text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-400'
            }`}
          >
            <CheckCircle2 className="h-3.5 w-3.5" />
            Solved Only
          </button>
        </div>
      </div>

      {/* Problemset Table */}
      <div className="rounded-xl border border-zinc-200 bg-white overflow-hidden dark:border-zinc-800 dark:bg-zinc-900/40 shadow-xs">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse font-sans text-xs">
            <thead>
              <tr className="bg-zinc-100/70 border-b border-zinc-200 text-zinc-500 dark:bg-zinc-900/80 dark:border-zinc-800 dark:text-zinc-400 font-mono uppercase text-[11px]">
                <th className="p-3 w-10 text-center">Status</th>
                <th className="p-3 w-24">Code</th>
                <th className="p-3">Title & Skills</th>
                <th className="p-3 w-24 text-center">Difficulty</th>
                <th className="p-3 w-32 text-center">Acceptance</th>
                <th className="p-3 w-20 text-right pr-4">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-200 dark:divide-zinc-800">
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

                    {/* Code */}
                    <td className="p-3 font-mono font-bold text-zinc-700 dark:text-zinc-300">
                      {p.code}
                    </td>

                    {/* Title & Tags */}
                    <td className="p-3 space-y-1">
                      <Link
                        href={`/workspace/${p.slug}`}
                        className="font-semibold text-zinc-900 dark:text-zinc-100 hover:text-emerald-600 dark:hover:text-emerald-400 hover:underline block text-sm"
                      >
                        {p.title}
                      </Link>
                      <div className="flex flex-wrap gap-1 items-center">
                        {p.tags.map((t) => (
                          <span
                            key={t.id}
                            className="text-[10px] px-1.5 py-0.2 rounded bg-zinc-100 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400 font-mono"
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
                        className="capitalize font-mono text-[10px] py-0 px-2"
                      >
                        {p.difficulty}
                      </Badge>
                    </td>

                    {/* Acceptance Rate */}
                    <td className="p-3 text-center font-mono text-zinc-500 text-xs">
                      <span className="font-semibold text-zinc-700 dark:text-zinc-300">
                        {passRate}%
                      </span>
                      <span className="text-[10px] block text-zinc-400">
                        ({p.accepted_count}/{p.submission_count})
                      </span>
                    </td>

                    {/* Solve Action */}
                    <td className="p-3 text-right pr-4">
                      <Link href={`/workspace/${p.slug}`}>
                        <Button
                          size="sm"
                          variant="outline"
                          className="h-7 text-xs font-mono border-zinc-300 dark:border-zinc-700 hover:bg-emerald-600 hover:text-white hover:border-emerald-600 transition-colors"
                        >
                          Solve
                        </Button>
                      </Link>
                    </td>
                  </tr>
                );
              })}

              {filteredProblems.length === 0 && (
                <tr>
                  <td colSpan={6} className="p-8 text-center text-zinc-500 font-mono text-xs">
                    No problems matched your filter criteria.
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
