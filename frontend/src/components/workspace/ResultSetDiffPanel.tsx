'use client';

import * as React from 'react';
import { ResultSetDiff, CellMismatch } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Tabs, TabsList, TabsTrigger, TabsContent } from '@/components/ui/tabs';
import { useExperiment } from '@/services/ab-testing';
import {
  CheckCircle2,
  XCircle,
  AlertTriangle,
  Clock,
  Layers,
  Columns,
  Eye,
  Info,
} from 'lucide-react';

interface ResultSetDiffPanelProps {
  diff: ResultSetDiff | null;
  isRunning?: boolean;
}

export function ResultSetDiffPanel({ diff, isRunning }: ResultSetDiffPanelProps) {
  const [activeTab, setActiveTab] = React.useState('status');
  const { variant: diffLayoutVariant } = useExperiment('workspace-diff-layout');

  if (isRunning) {
    return (
      <div className="h-full flex flex-col items-center justify-center p-6 text-zinc-400 space-y-3 bg-zinc-950 font-mono text-xs">
        <div className="h-6 w-6 border-2 border-emerald-500 border-t-transparent rounded-full animate-spin" />
        <p className="animate-pulse">Evaluating query inside sandbox...</p>
      </div>
    );
  }

  if (!diff) {
    return (
      <div className="h-full flex flex-col items-center justify-center p-6 text-zinc-500 space-y-2 bg-zinc-950 font-mono text-xs text-center">
        <div className="h-8 w-8 rounded-full bg-zinc-900 border border-zinc-800 flex items-center justify-center text-zinc-400">
          <Eye className="h-4 w-4" />
        </div>
        <p className="text-zinc-400 font-semibold">Ready for Execution</p>
        <p className="max-w-xs text-zinc-500 text-[11px]">
          Press <kbd className="px-1.5 py-0.5 rounded bg-zinc-800 text-zinc-300">Ctrl+Enter</kbd> to dry-run against public testcases, or click Submit.
        </p>
      </div>
    );
  }

  const isAccepted = diff.diff_summary.status === 'AC';
  const mismatchedCellsMap = new Map<string, CellMismatch>();
  diff.diff_summary.mismatched_cells?.forEach((c) => {
    mismatchedCellsMap.set(`${c.row_index}-${c.col_index}`, c);
  });

  return (
    <div className="h-full flex flex-col bg-zinc-950 text-zinc-300 text-xs overflow-hidden">
      {/* Top Tabs Bar */}
      <div className="h-9 border-b border-zinc-800 bg-zinc-900/60 px-2 flex items-center justify-between shrink-0">
        <Tabs value={activeTab} onValueChange={setActiveTab} className="w-auto">
          <TabsList className="bg-transparent h-7 p-0 gap-1">
            <TabsTrigger value="status" className="h-6 text-xs px-2.5 data-[state=active]:bg-zinc-800">
              <span className="flex items-center gap-1.5">
                {isAccepted ? (
                  <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
                ) : (
                  <XCircle className="h-3.5 w-3.5 text-rose-400" />
                )}
                Verdict
              </span>
            </TabsTrigger>
            <TabsTrigger value="actual" className="h-6 text-xs px-2.5 data-[state=active]:bg-zinc-800">
              Your Output ({diff.actual.total_rows}r)
            </TabsTrigger>
            <TabsTrigger value="expected" className="h-6 text-xs px-2.5 data-[state=active]:bg-zinc-800">
              Expected Output ({diff.expected.total_rows}r)
            </TabsTrigger>
            <TabsTrigger value="diff" className="h-6 text-xs px-2.5 data-[state=active]:bg-zinc-800">
              Visual Diff
            </TabsTrigger>
          </TabsList>
        </Tabs>

        {/* Small Status indicator */}
        <div className="flex items-center gap-2 font-mono text-[11px]">
          <Badge
            variant={isAccepted ? 'success' : 'danger'}
            className="font-mono text-[10px] py-0"
          >
            {isAccepted ? 'Accepted (AC)' : diff.diff_summary.status}
          </Badge>
        </div>
      </div>

      {/* Tab Panels */}
      <div className="flex-1 overflow-y-auto p-4">
        {/* 1. Status & Telemetry Tab */}
        {activeTab === 'status' && (
          <div className="space-y-4 max-w-2xl">
            <div className="flex items-start gap-3 p-4 rounded-xl border border-zinc-800 bg-zinc-900/50">
              {isAccepted ? (
                <div className="p-2 rounded-lg bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
                  <CheckCircle2 className="h-6 w-6" />
                </div>
              ) : (
                <div className="p-2 rounded-lg bg-rose-500/10 text-rose-400 border border-rose-500/20">
                  <XCircle className="h-6 w-6" />
                </div>
              )}
              <div className="space-y-1">
                <h3 className="font-bold text-base text-zinc-100 font-mono">
                  {isAccepted ? 'Accepted (Correct Answer)' : 'Wrong Answer'}
                </h3>
                <p className="text-zinc-400 text-xs">
                  {diff.diff_summary.hint_message || 'Result set matched reference hashes.'}
                </p>
              </div>
            </div>

            {/* Metrics Grid */}
            <div className="grid grid-cols-3 gap-3 font-mono">
              <div className="p-3 rounded-lg border border-zinc-800/80 bg-zinc-900/30">
                <span className="text-[10px] text-zinc-500 block uppercase">Test Dataset</span>
                <span className="text-xs font-semibold text-zinc-200">{diff.dataset_name}</span>
              </div>
              <div className="p-3 rounded-lg border border-zinc-800/80 bg-zinc-900/30">
                <span className="text-[10px] text-zinc-500 block uppercase">Row Count</span>
                <span className="text-xs font-semibold text-zinc-200">
                  {diff.actual.total_rows} actual / {diff.expected.total_rows} exp
                </span>
              </div>
              <div className="p-3 rounded-lg border border-zinc-800/80 bg-zinc-900/30">
                <span className="text-[10px] text-zinc-500 block uppercase">Order Mode</span>
                <span className="text-xs font-semibold text-zinc-200">
                  {diff.strict_order ? 'Strict (ORDER BY)' : 'Multiset (Any)'}
                </span>
              </div>
            </div>
          </div>
        )}

        {/* 2. Actual Table Tab */}
        {activeTab === 'actual' && (
          <div className="space-y-2">
            <div className="text-xs text-zinc-400 font-mono">
              Showing first {diff.actual.rows.length} rows returned by your query:
            </div>
            <div className="border border-zinc-800 rounded-lg overflow-x-auto">
              <table className="w-full text-left border-collapse font-mono text-xs">
                <thead>
                  <tr className="bg-zinc-900/80 border-b border-zinc-800 text-zinc-400">
                    <th className="p-2 w-10 text-center text-zinc-500">#</th>
                    {diff.actual.columns.map((c, i) => (
                      <th key={i} className="p-2 font-semibold text-zinc-300">
                        {c}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-800/60">
                  {diff.actual.rows.map((row, rIdx) => (
                    <tr key={rIdx} className="hover:bg-zinc-900/40">
                      <td className="p-2 text-center text-zinc-500">{rIdx + 1}</td>
                      {row.map((cell, cIdx) => (
                        <td key={cIdx} className="p-2 whitespace-nowrap">
                          {cell === null ? (
                            <span className="italic text-zinc-500">NULL</span>
                          ) : (
                            String(cell)
                          )}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {/* 3. Expected Table Tab */}
        {activeTab === 'expected' && (
          <div className="space-y-2">
            <div className="text-xs text-zinc-400 font-mono">
              Reference output for {diff.dataset_name}:
            </div>
            <div className="border border-zinc-800 rounded-lg overflow-x-auto">
              <table className="w-full text-left border-collapse font-mono text-xs">
                <thead>
                  <tr className="bg-zinc-900/80 border-b border-zinc-800 text-zinc-400">
                    <th className="p-2 w-10 text-center text-zinc-500">#</th>
                    {diff.expected.columns.map((c, i) => (
                      <th key={i} className="p-2 font-semibold text-zinc-300">
                        {c}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody className="divide-y divide-zinc-800/60">
                  {diff.expected.rows.map((row, rIdx) => (
                    <tr key={rIdx} className="hover:bg-zinc-900/40">
                      <td className="p-2 text-center text-zinc-500">{rIdx + 1}</td>
                      {row.map((cell, cIdx) => (
                        <td key={cIdx} className="p-2 whitespace-nowrap">
                          {cell === null ? (
                            <span className="italic text-zinc-500">NULL</span>
                          ) : (
                            String(cell)
                          )}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {/* 4. Visual Diff Tab with Cell Mismatch Precision */}
        {activeTab === 'diff' && (
          <div className="space-y-4">
            {diffLayoutVariant === 'side-by-side' ? (
              // Side-by-Side 2-Column Diff (A/B Test Variant)
              <div className="grid grid-cols-2 gap-4">
                {/* Left: Your Output */}
                <div className="space-y-2 border border-zinc-800 rounded-lg p-2 bg-zinc-950">
                  <span className="font-mono text-xs font-bold text-zinc-400 block px-1">
                    Your Output
                  </span>
                  <div className="overflow-x-auto">
                    <table className="w-full text-left border-collapse font-mono text-[11px]">
                      <thead>
                        <tr className="border-b border-zinc-800 text-zinc-400">
                          {diff.actual.columns.map((c, i) => (
                            <th key={i} className="p-1.5">{c}</th>
                          ))}
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-zinc-800">
                        {diff.actual.rows.map((row, rIdx) => {
                          const isRowMismatch = diff.diff_summary.mismatched_row_indices.includes(rIdx);
                          return (
                            <tr key={rIdx} className={isRowMismatch ? 'bg-rose-950/20' : ''}>
                              {row.map((val, cIdx) => {
                                const cellMismatch = mismatchedCellsMap.get(`${rIdx}-${cIdx}`);
                                return (
                                  <td
                                    key={cIdx}
                                    className={`p-1.5 whitespace-nowrap ${
                                      cellMismatch
                                        ? 'bg-rose-500/20 text-rose-300 font-bold border border-rose-500/40'
                                        : ''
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
                <div className="space-y-2 border border-zinc-800 rounded-lg p-2 bg-zinc-950">
                  <span className="font-mono text-xs font-bold text-zinc-400 block px-1">
                    Expected Output
                  </span>
                  <div className="overflow-x-auto">
                    <table className="w-full text-left border-collapse font-mono text-[11px]">
                      <thead>
                        <tr className="border-b border-zinc-800 text-zinc-400">
                          {diff.expected.columns.map((c, i) => (
                            <th key={i} className="p-1.5">{c}</th>
                          ))}
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-zinc-800">
                        {diff.expected.rows.map((row, rIdx) => (
                          <tr key={rIdx}>
                            {row.map((val, cIdx) => (
                              <td key={cIdx} className="p-1.5 whitespace-nowrap text-zinc-300">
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
              // Unified Diff View with Cell Highlighting & Tooltips
              <div className="space-y-3">
                <div className="flex items-center gap-2 text-xs font-mono text-zinc-400">
                  <Info className="h-4 w-4 text-blue-400" />
                  <span>Cells highlighted in <strong className="text-rose-400">red</strong> have value or type discrepancies:</span>
                </div>

                <div className="border border-zinc-800 rounded-lg overflow-x-auto">
                  <table className="w-full text-left border-collapse font-mono text-xs">
                    <thead>
                      <tr className="bg-zinc-900 border-b border-zinc-800 text-zinc-400">
                        <th className="p-2 w-10 text-center text-zinc-500">Row</th>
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
                            className={`transition-colors ${
                              isRowMismatch ? 'bg-rose-950/20' : 'hover:bg-zinc-900/30'
                            }`}
                          >
                            <td className="p-2 text-center text-zinc-500">{rIdx + 1}</td>
                            {row.map((cell, cIdx) => {
                              const cellMismatch = mismatchedCellsMap.get(`${rIdx}-${cIdx}`);
                              return (
                                <td
                                  key={cIdx}
                                  className={`p-2 whitespace-nowrap transition-colors ${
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
      </div>
    </div>
  );
}
