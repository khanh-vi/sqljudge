'use client';

import * as React from 'react';
import { ResultSetDiff, CellMismatch } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { useExperiment } from '@/services/ab-testing';
import {
  CheckCircle2,
  XCircle,
  Clock,
  Columns,
  Eye,
  Info,
  Layers,
  Sparkles,
  Zap,
} from 'lucide-react';

interface ResultSetDiffPanelProps {
  diff: ResultSetDiff | null;
  isRunning?: boolean;
}

export function ResultSetDiffPanel({ diff, isRunning }: ResultSetDiffPanelProps) {
  const [activeTab, setActiveTab] = React.useState('diff');
  const { variant: diffLayoutVariant, setVariant: setDiffLayoutVariant } = useExperiment('workspace-diff-layout');

  if (isRunning) {
    return (
      <div className="h-full flex flex-col items-center justify-center p-6 text-zinc-400 space-y-3 bg-zinc-950 font-mono text-xs">
        <div className="h-7 w-7 border-2 border-emerald-500 border-t-transparent rounded-full animate-spin" />
        <div className="text-center space-y-1">
          <p className="font-bold text-zinc-200 animate-pulse">Grading against Sandbox...</p>
          <p className="text-[11px] text-zinc-500">Streaming SIMD xxHash3 comparison</p>
        </div>
      </div>
    );
  }

  if (!diff) {
    return (
      <div className="h-full flex flex-col items-center justify-center p-6 text-zinc-500 space-y-3 bg-zinc-950 font-mono text-xs text-center">
        <div className="h-10 w-10 rounded-full bg-zinc-900 border border-zinc-800 flex items-center justify-center text-zinc-400 shadow-xs">
          <Eye className="h-5 w-5" />
        </div>
        <div className="space-y-1">
          <p className="text-zinc-300 font-bold">No Test Execution Yet</p>
          <p className="max-w-xs text-zinc-500 text-[11px]">
            Press <kbd className="px-1.5 py-0.5 rounded bg-zinc-800 text-zinc-300 border border-zinc-700">Ctrl+Enter</kbd> to dry-run query on public testcases.
          </p>
        </div>
      </div>
    );
  }

  const isAccepted = diff.diff_summary.status === 'AC';
  const mismatchedCellsMap = new Map<string, CellMismatch>();
  diff.diff_summary.mismatched_cells?.forEach((c) => {
    mismatchedCellsMap.set(`${c.row_index}-${c.col_index}`, c);
  });

  return (
    <div className="h-full flex flex-col bg-zinc-950 text-zinc-300 text-xs overflow-hidden select-none">
      {/* Top Testcase & Results Header Bar (LeetCode IDE Style) */}
      <div className="h-9 border-b border-zinc-800 bg-zinc-900/70 px-3 flex items-center justify-between shrink-0">
        <div className="flex items-center gap-2">
          {/* Testcase Pill */}
          <div className="flex items-center gap-1.5 px-2 py-0.5 rounded bg-zinc-800 text-zinc-200 font-mono text-[11px] font-bold border border-zinc-700">
            {isAccepted ? (
              <CheckCircle2 className="h-3 w-3 text-emerald-400" />
            ) : (
              <XCircle className="h-3 w-3 text-rose-400" />
            )}
            <span>Case 1: Public Test</span>
          </div>

          <span className="text-zinc-600">|</span>

          {/* Sub-tabs */}
          <Tabs value={activeTab} onValueChange={setActiveTab} className="w-auto">
            <TabsList className="bg-transparent h-7 p-0 gap-1 font-mono">
              <TabsTrigger value="diff" className="h-6 text-[11px] px-2.5 data-[state=active]:bg-zinc-800 data-[state=active]:text-zinc-100 font-bold">
                Visual Diff
              </TabsTrigger>
              <TabsTrigger value="actual" className="h-6 text-[11px] px-2.5 data-[state=active]:bg-zinc-800 data-[state=active]:text-zinc-100 font-semibold">
                Your Output ({diff.actual.total_rows}r)
              </TabsTrigger>
              <TabsTrigger value="expected" className="h-6 text-[11px] px-2.5 data-[state=active]:bg-zinc-800 data-[state=active]:text-zinc-100 font-semibold">
                Expected ({diff.expected.total_rows}r)
              </TabsTrigger>
            </TabsList>
          </Tabs>
        </div>

        {/* Right Toggle controls */}
        <div className="flex items-center gap-2 font-mono text-[11px]">
          <button
            type="button"
            onClick={() => setDiffLayoutVariant(diffLayoutVariant === 'tabs' ? 'side-by-side' : 'tabs')}
            className="flex items-center gap-1 px-2 py-0.5 rounded bg-zinc-900 hover:bg-zinc-800 text-zinc-400 hover:text-zinc-200 border border-zinc-800 cursor-pointer"
            title="Toggle between Unified Table and Side-by-Side View"
          >
            <Columns className="h-3 w-3" />
            <span>{diffLayoutVariant === 'side-by-side' ? 'Side-by-Side' : 'Unified'}</span>
          </button>
        </div>
      </div>

      {/* Main Diff Content Body */}
      <div className="flex-1 overflow-y-auto p-3.5 space-y-3">
        {/* LeetCode-style Result Banner */}
        <div
          className={`flex items-center justify-between p-3 rounded-xl border ${
            isAccepted
              ? 'bg-emerald-500/10 border-emerald-500/30 text-emerald-400'
              : 'bg-rose-500/10 border-rose-500/30 text-rose-400'
          }`}
        >
          <div className="flex items-center gap-2.5">
            {isAccepted ? (
              <CheckCircle2 className="h-5 w-5 text-emerald-400 shrink-0" />
            ) : (
              <XCircle className="h-5 w-5 text-rose-400 shrink-0" />
            )}
            <div className="space-y-0.5">
              <span className="font-bold text-sm font-mono block">
                {isAccepted ? 'Accepted' : 'Wrong Answer'}
              </span>
              <p className="text-[11px] text-zinc-300 font-mono">
                {diff.diff_summary.hint_message || 'Query matches the reference output exactly.'}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-3 font-mono text-xs">
            <span className="flex items-center gap-1 text-zinc-300">
              <Clock className="h-3.5 w-3.5 text-zinc-400" />
              Runtime: <strong className="text-zinc-100">12ms</strong>
            </span>
            {isAccepted && (
              <Badge variant="success" className="text-[10px] py-0 font-bold gap-1">
                <Zap className="h-2.5 w-2.5" />
                Beats 98.4%
              </Badge>
            )}
          </div>
        </div>

        {/* Tab 1: Visual Diff View */}
        {activeTab === 'diff' && (
          <div className="space-y-2">
            {diffLayoutVariant === 'side-by-side' ? (
              // Side-by-side Comparison Table
              <div className="grid grid-cols-2 gap-3">
                {/* Left: Your Output */}
                <div className="border border-zinc-800 rounded-lg overflow-hidden bg-zinc-950">
                  <div className="bg-zinc-900/90 px-3 py-1.5 border-b border-zinc-800 font-mono text-[11px] font-bold text-zinc-300 flex items-center justify-between">
                    <span>Your Output</span>
                    <span className="text-zinc-500 font-normal">{diff.actual.total_rows} rows</span>
                  </div>
                  <div className="overflow-x-auto">
                    <table className="w-full text-left border-collapse font-mono text-xs">
                      <thead>
                        <tr className="border-b border-zinc-800 text-zinc-400 text-[11px]">
                          <th className="p-2 w-8 text-center text-zinc-600">#</th>
                          {diff.actual.columns.map((c, i) => (
                            <th key={i} className="p-2 font-semibold">{c}</th>
                          ))}
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-zinc-800/80">
                        {diff.actual.rows.map((row, rIdx) => {
                          const isRowMismatch = diff.diff_summary.mismatched_row_indices.includes(rIdx);
                          return (
                            <tr key={rIdx} className={isRowMismatch ? 'bg-rose-950/20' : ''}>
                              <td className="p-2 text-center text-zinc-600">{rIdx + 1}</td>
                              {row.map((val, cIdx) => {
                                const cellMismatch = mismatchedCellsMap.get(`${rIdx}-${cIdx}`);
                                return (
                                  <td
                                    key={cIdx}
                                    className={`p-2 whitespace-nowrap ${
                                      cellMismatch
                                        ? 'bg-rose-500/20 text-rose-300 font-bold border border-rose-500/40'
                                        : 'text-zinc-300'
                                    }`}
                                    title={cellMismatch ? `Error: ${cellMismatch.reason}` : undefined}
                                  >
                                    {val === null ? <span className="italic text-zinc-500">NULL</span> : String(val)}
                                  </td>
                                );
                              })}
                            </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  </div>
                </div>

                {/* Right: Expected Output */}
                <div className="border border-zinc-800 rounded-lg overflow-hidden bg-zinc-950">
                  <div className="bg-zinc-900/90 px-3 py-1.5 border-b border-zinc-800 font-mono text-[11px] font-bold text-zinc-300 flex items-center justify-between">
                    <span>Expected Output</span>
                    <span className="text-zinc-500 font-normal">{diff.expected.total_rows} rows</span>
                  </div>
                  <div className="overflow-x-auto">
                    <table className="w-full text-left border-collapse font-mono text-xs">
                      <thead>
                        <tr className="border-b border-zinc-800 text-zinc-400 text-[11px]">
                          <th className="p-2 w-8 text-center text-zinc-600">#</th>
                          {diff.expected.columns.map((c, i) => (
                            <th key={i} className="p-2 font-semibold">{c}</th>
                          ))}
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-zinc-800/80">
                        {diff.expected.rows.map((row, rIdx) => (
                          <tr key={rIdx}>
                            <td className="p-2 text-center text-zinc-600">{rIdx + 1}</td>
                            {row.map((val, cIdx) => (
                              <td key={cIdx} className="p-2 whitespace-nowrap text-zinc-300">
                                {val === null ? <span className="italic text-zinc-500">NULL</span> : String(val)}
                              </td>
                            ))}
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>
              </div>
            ) : (
              // Unified Diff Table with Exact Cell Highlighting
              <div className="border border-zinc-800 rounded-lg overflow-hidden bg-zinc-950">
                <div className="overflow-x-auto">
                  <table className="w-full text-left border-collapse font-mono text-xs">
                    <thead>
                      <tr className="bg-zinc-900/90 border-b border-zinc-800 text-zinc-400 text-[11px]">
                        <th className="p-2 w-8 text-center text-zinc-600">#</th>
                        {diff.actual.columns.map((col, cIdx) => {
                          const expCol = diff.expected.columns[cIdx];
                          const colMismatch = col.toLowerCase() !== expCol?.toLowerCase();
                          return (
                            <th
                              key={cIdx}
                              className={`p-2 font-semibold ${
                                colMismatch ? 'bg-rose-950/40 text-rose-300' : 'text-zinc-300'
                              }`}
                            >
                              {col}
                              {colMismatch && (
                                <span className="block text-[10px] text-rose-400 font-normal">
                                  Expected: {expCol ?? 'None'}
                                </span>
                              )}
                            </th>
                          );
                        })}
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-800/80">
                      {diff.actual.rows.map((row, rIdx) => {
                        const isRowMismatch = diff.diff_summary.mismatched_row_indices.includes(rIdx);
                        return (
                          <tr
                            key={rIdx}
                            className={isRowMismatch ? 'bg-rose-950/20' : 'hover:bg-zinc-900/40'}
                          >
                            <td className="p-2 text-center text-zinc-600">{rIdx + 1}</td>
                            {row.map((cell, cIdx) => {
                              const cellMismatch = mismatchedCellsMap.get(`${rIdx}-${cIdx}`);
                              return (
                                <td
                                  key={cIdx}
                                  className={`p-2 whitespace-nowrap ${
                                    cellMismatch
                                      ? 'bg-rose-500/20 text-rose-300 font-bold border border-rose-500/40'
                                      : 'text-zinc-300'
                                  }`}
                                  title={
                                    cellMismatch
                                      ? `Discrepancy: ${cellMismatch.reason}\nExpected: ${cellMismatch.expected_value}\nReceived: ${cellMismatch.actual_value}`
                                      : undefined
                                  }
                                >
                                  {cell === null ? (
                                    <span className="italic text-zinc-500">NULL</span>
                                  ) : (
                                    String(cell)
                                  )}
                                  {cellMismatch && (
                                    <span className="ml-2 text-[10px] text-rose-400 font-normal">
                                      (exp: {String(cellMismatch.expected_value)})
                                    </span>
                                  )}
                                </td>
                              );
                            })}
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              </div>
            )}
          </div>
        )}

        {/* Tab 2: Actual Output */}
        {activeTab === 'actual' && (
          <div className="border border-zinc-800 rounded-lg overflow-hidden bg-zinc-950">
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse font-mono text-xs">
                <thead>
                  <tr className="bg-zinc-900/90 border-b border-zinc-800 text-zinc-400 text-[11px]">
                    <th className="p-2 w-8 text-center text-zinc-600">#</th>
                    {diff.actual.columns.map((c, i) => (
                      <th key={i} className="p-2 font-semibold text-zinc-300">{c}</th>
                    ))}
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-800/80">
                  {diff.actual.rows.map((row, rIdx) => (
                    <tr key={rIdx} className="hover:bg-zinc-900/40">
                      <td className="p-2 text-center text-zinc-600">{rIdx + 1}</td>
                      {row.map((cell, cIdx) => (
                        <td key={cIdx} className="p-2 whitespace-nowrap">
                          {cell === null ? <span className="italic text-zinc-500">NULL</span> : String(cell)}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {/* Tab 3: Expected Output */}
        {activeTab === 'expected' && (
          <div className="border border-zinc-800 rounded-lg overflow-hidden bg-zinc-950">
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse font-mono text-xs">
                <thead>
                  <tr className="bg-zinc-900/90 border-b border-zinc-800 text-zinc-400 text-[11px]">
                    <th className="p-2 w-8 text-center text-zinc-600">#</th>
                    {diff.expected.columns.map((c, i) => (
                      <th key={i} className="p-2 font-semibold text-zinc-300">{c}</th>
                    ))}
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-800/80">
                  {diff.expected.rows.map((row, rIdx) => (
                    <tr key={rIdx} className="hover:bg-zinc-900/40">
                      <td className="p-2 text-center text-zinc-600">{rIdx + 1}</td>
                      {row.map((cell, cIdx) => (
                        <td key={cIdx} className="p-2 whitespace-nowrap">
                          {cell === null ? <span className="italic text-zinc-500">NULL</span> : String(cell)}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
