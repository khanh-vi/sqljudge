'use client';

import * as React from 'react';
import Link from 'next/link';
import { Problem, Tag } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  Search,
  CheckCircle2,
  ArrowRight,
  Minus,
  X,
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
    <div className="space-y-3 font-sans">
      {/* Search and Filters Bar */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-2.5 p-2.5 rounded-lg border border-white/[0.07] bg-[#121215]">
        <div className="relative flex-1">
          <Search className="absolute left-3 top-2 h-3.5 w-3.5 text-zinc-500" />
          <input
            type="text"
            placeholder="Search problems by code, title, or skill..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-white/[0.08] bg-[#16161a] pl-9 pr-3 py-1 text-xs text-zinc-200 placeholder-zinc-500 focus:outline-none focus:border-amber-500/50 font-mono transition-colors"
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {/* Difficulty Dropdown */}
          <select
            value={selectedDifficulty}
            onChange={(e) => setSelectedDifficulty(e.target.value)}
            className="h-7 rounded-md border border-white/[0.08] bg-[#16161a] px-2 text-xs text-zinc-300 focus:outline-none font-mono cursor-pointer"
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
            className="h-7 rounded-md border border-white/[0.08] bg-[#16161a] px-2 text-xs text-zinc-300 focus:outline-none font-mono cursor-pointer"
          >
            <option value="all">All Skills</option>
            {tags.map((t) => (
              <option key={t.id} value={t.slug}>
                {t.name}
              </option>
            ))}
          </select>

          {/* Solved Filter */}
          <button
            type="button"
            onClick={() => setSolvedOnly(!solvedOnly)}
            className={`h-7 px-2.5 rounded-md border text-xs font-mono flex items-center gap-1.5 transition-colors cursor-pointer ${
              solvedOnly
                ? 'bg-emerald-500/15 border-emerald-500/40 text-emerald-400 font-bold'
                : 'border-white/[0.08] bg-[#16161a] text-zinc-400 hover:text-zinc-200'
            }`}
          >
            <CheckCircle2 className="h-3 w-3" />
            Solved
          </button>
        </div>
      </div>

      {/* Crisp Single-Border Problemset Table (h-11 compact rows) */}
      <div className="rounded-lg border border-white/[0.07] bg-[#121215] overflow-hidden shadow-2xl">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse text-xs">
            <thead>
              <tr className="bg-[#16161a] border-b border-white/[0.08] text-zinc-400 font-mono uppercase text-[11px]">
                <th className="px-3 py-2 w-10 text-center">Status</th>
                <th className="px-3 py-2 w-24">Code</th>
                <th className="px-3 py-2">Title & Skills</th>
                <th className="px-3 py-2 w-24 text-center">Difficulty</th>
                <th className="px-3 py-2 w-32 text-center">Acceptance</th>
                <th className="px-3 py-2 w-20 text-right pr-4">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/[0.04]">
              {filteredProblems.map((p) => {
                const passRate =
                  p.submission_count > 0
                    ? Math.round((p.accepted_count / p.submission_count) * 100)
                    : 0;

                return (
                  <tr
                    key={p.id}
                    className="h-11 hover:bg-zinc-800/30 transition-colors group"
                  >
                    {/* Status Column */}
                    <td className="px-3 py-1 text-center">
                      {p.is_solved ? (
                        <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400 inline-block" />
                      ) : (
                        <Minus className="h-3 w-3 text-zinc-700 inline-block" />
                      )}
                    </td>

                    {/* Problem Code */}
                    <td className="px-3 py-1 font-mono font-bold text-amber-400 text-xs">
                      {p.code}
                    </td>

                    {/* Title & Inline Skill Tag Pills */}
                    <td className="px-3 py-1">
                      <div className="flex items-center gap-2 flex-wrap">
                        <Link
                          href={`/workspace/${p.slug}`}
                          className="font-medium text-zinc-200 hover:text-amber-400 hover:underline transition-colors truncate max-w-sm"
                        >
                          {p.title}
                        </Link>
                        <div className="hidden sm:flex items-center gap-1">
                          {p.tags.map((t) => (
                            <span
                              key={t.id}
                              className="text-[11px] px-2 py-0.5 rounded-md bg-zinc-800/80 text-zinc-300 border border-white/5 font-mono"
                            >
                              {t.name}
                            </span>
                          ))}
                        </div>
                      </div>
                    </td>

                    {/* Difficulty Badge */}
                    <td className="px-3 py-1 text-center">
                      <span
                        className={`font-mono text-[11px] font-bold px-2 py-0.5 rounded uppercase ${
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

                    {/* Acceptance Rate Progress Bar */}
                    <td className="px-3 py-1 text-center font-mono text-[11px]">
                      <div className="flex items-center justify-center gap-2">
                        <span className="font-semibold text-zinc-300 w-8 text-right">
                          {passRate}%
                        </span>
                        <div className="w-14 h-1.5 bg-zinc-800 rounded-full overflow-hidden">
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

                    {/* Action */}
                    <td className="px-3 py-1 text-right pr-4">
                      <Link href={`/workspace/${p.slug}`}>
                        <Button
                          size="sm"
                          variant="ghost"
                          className="h-7 text-xs font-mono font-medium text-zinc-400 hover:text-amber-400 hover:bg-zinc-800/80 transition-colors"
                        >
                          Solve →
                        </Button>
                      </Link>
                    </td>
                  </tr>
                );
              })}

              {filteredProblems.length === 0 && (
                <tr>
                  <td colSpan={6} className="p-8 text-center text-zinc-500 font-mono text-xs">
                    No problems matched your query.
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
