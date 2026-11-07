'use client';

import * as React from 'react';
import { ResultSetDiff, CellMismatch } from '@/types/fulgor';
import { useExperiment } from '@/services/ab-testing';
import {
  CheckCircle2,
  XCircle,
  Clock,
  Columns,
  Eye,
  Info,
  Zap,
} from 'lucide-react';

interface ResultSetDiffPanelProps {
  diff: ResultSetDiff | null;
  isRunning?: boolean;
}

function isNumericValue(colName: string, val: unknown): boolean {
  if (typeof val === 'number') return true;
  const upper = colName.toUpperCase();
  return (
    upper.includes('DIEM') ||
    upper.includes('PRICE') ||
    upper.includes('QUANTITY') ||
    upper.includes('TOTAL') ||
    upper.includes('COUNT') ||
    upper.includes('IMPROVEMENT') ||
    upper.includes('FREIGHT')
  );
}

function formatCellDisplay(colName: string, val: unknown): string {
  if (val === null || val === undefined) return 'NULL';
  if (typeof val === 'number') {
    if (colName.toUpperCase().includes('DIEM') || colName.toUpperCase().includes('PRICE') || colName.toUpperCase().includes('TOTAL')) {
      return val.toFixed(2);
    }
    return String(val);
  }
  return String(val);
}

export function ResultSetDiffPanel({ diff, isRunning }: ResultSetDiffPanelProps) {
  const [activeTab, setActiveTab] = React.useState<'diff' | 'actual' | 'expected'>('diff');
  const { variant: diffLayoutVariant, setVariant: setDiffLayoutVariant } = useExperiment('workspace-diff-layout');

  if (isRunning) {
    return (
      <div className="h-full flex flex-col items-center justify-center p-6 text-zinc-400 space-y-3 bg-[#121215] font-mono text-xs">
        <div className="h-6 w-6 border-2 border-amber-500 border-t-transparent rounded-full animate-spin" />
        <div className="text-center space-y-1">
          <p className="font-bold text-zinc-200 animate-pulse">Running in Sandbox...</p>
          <p className="text-[11px] text-zinc-500">Streaming SIMD xxHash3 verification</p>
        </div>
      </div>
    );
  }

  if (!diff) {
    return (
      <div className="h-full flex flex-col items-center justify-center p-6 text-zinc-500 space-y-2.5 bg-[#121215] font-mono text-xs text-center select-none">
        <div className="h-9 w-9 rounded-full bg-[#16161a] border border-white/[0.08] flex items-center justify-center text-zinc-400 shadow-xs">
          <Eye className="h-4 w-4" />
        </div>
        <div className="space-y-1">
          <p className="text-zinc-300 font-semibold font-sans">No Execution Results</p>
          <p className="max-w-xs text-zinc-500 text-[11px] font-sans">
            Execute query with <kbd className="px-1.5 py-0.5 rounded bg-zinc-800 text-zinc-300 border border-white/10 font-sans">⌘↵</kbd> or click Run to inspect ResultSet.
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
    <div className="h-full flex flex-col bg-[#121215] text-zinc-300 text-xs overflow-hidden select-none">
      {/* Panel Header Bar (h-9 px-3 bg-[#16161a] border-b border-white/[0.07]) */}
      <div className="h-9 px-3 bg-[#16161a] border-b border-white/[0.07] flex items-center justify-between shrink-0 font-mono text-xs">
        {/* Left Sub-tabs */}
        <div className="flex items-center gap-1.5">
          {/* Verdict Status Indicator */}
          <div
            className={`flex items-center gap-1.5 px-2 py-0.5 rounded text-[11px] font-bold border ${
              isAccepted
                ? 'bg-emerald-500/15 border-emerald-500/30 text-emerald-400'
                : 'bg-rose-500/15 border-rose-500/30 text-rose-400'
            }`}
          >
            {isAccepted ? (
              <CheckCircle2 className="h-3 w-3" />
            ) : (
              <XCircle className="h-3 w-3" />
            )}
            <span>{isAccepted ? 'Accepted' : 'Wrong Answer'}</span>
          </div>

          <span className="text-zinc-600">|</span>

          {/* Tab buttons */}
          <button
            type="button"
            onClick={() => setActiveTab('diff')}
            className={`px-2 py-1 rounded text-xs transition-colors cursor-pointer ${
              activeTab === 'diff'
                ? 'bg-zinc-800 text-zinc-100 font-bold border border-white/[0.07]'
                : 'text-zinc-400 hover:text-zinc-200'
            }`}
          >
            {isAccepted ? `Output (${diff.actual.total_rows}r)` : 'Diff Grid'}
          </button>
          {!isAccepted && (
            <>
              <button
                type="button"
                onClick={() => setActiveTab('actual')}
                className={`px-2 py-1 rounded text-xs transition-colors cursor-pointer ${
                  activeTab === 'actual'
                    ? 'bg-zinc-800 text-zinc-100 font-bold border border-white/[0.07]'
                    : 'text-zinc-400 hover:text-zinc-200'
                }`}
              >
                Your Output
              </button>
              <button
                type="button"
                onClick={() => setActiveTab('expected')}
                className={`px-2 py-1 rounded text-xs transition-colors cursor-pointer ${
                  activeTab === 'expected'
                    ? 'bg-zinc-800 text-zinc-100 font-bold border border-white/[0.07]'
                    : 'text-zinc-400 hover:text-zinc-200'
                }`}
              >
                Expected
              </button>
            </>
          )}
        </div>

        {/* Right Telemetry & Layout Switch */}
        <div className="flex items-center gap-3 text-[11px] text-zinc-400">
          <span className="flex items-center gap-1 text-zinc-400 hidden sm:flex">
            <Clock className="h-3 w-3 text-zinc-500" />
            <span>12ms</span>
          </span>

          {isAccepted && (
            <span className="text-emerald-400 font-bold hidden md:inline">
              Beats 98.4%
            </span>
          )}

          {!isAccepted && (
            <button
              type="button"
              onClick={() => setDiffLayoutVariant(diffLayoutVariant === 'tabs' ? 'side-by-side' : 'tabs')}
              className="flex items-center gap-1 px-2 py-0.5 rounded bg-[#121215] hover:bg-zinc-800 text-zinc-400 hover:text-zinc-200 border border-white/[0.08] cursor-pointer transition-colors"
              title="Toggle between Unified Table and 2-Column Side-by-Side View"
            >
              <Columns className="h-3 w-3" />
              <span>{diffLayoutVariant === 'side-by-side' ? 'Side-by-Side' : 'Unified'}</span>
            </button>
          )}
        </div>
      </div>

      {/* Spreadsheet Grid Container (DataGrip / Supabase Studio Style) */}
      <div className="flex-1 overflow-auto bg-[#09090b]">
        {/* Diagnostic Banner if there is an error message */}
        {!isAccepted && diff.diff_summary.hint_message && (
          <div className="px-3 py-2 bg-rose-950/20 border-b border-rose-500/20 text-rose-300 font-mono text-xs flex items-center gap-2">
            <Info className="h-3.5 w-3.5 text-rose-400 shrink-0" />
            <span>{diff.diff_summary.hint_message}</span>
          </div>
        )}

        {/* 1. ACCEPTED: Single Full-Width ResultSet Grid */}
        {isAccepted ? (
          <table className="text-xs font-mono border-collapse w-full">
            <thead>
              <tr>
                <th className="sticky top-0 z-10 bg-[#141417] text-zinc-500 font-medium px-2 py-1.5 text-center border-b border-r border-white/[0.08] select-none w-10">
                  #
                </th>
                {diff.actual.columns.map((c, i) => {
                  const isNum = isNumericValue(c, diff.actual.rows[0]?.[i]);
                  return (
                    <th
                      key={i}
                      className={`sticky top-0 z-10 bg-[#18181c] text-zinc-400 font-medium px-3 py-1.5 border-b border-r border-white/[0.08] select-none ${
                        isNum ? 'text-right' : 'text-left'
                      }`}
                    >
                      {c}
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody>
              {diff.actual.rows.map((row, rIdx) => (
                <tr key={rIdx} className="hover:bg-zinc-900/40 transition-colors">
                  <td className="px-2 py-1 h-7 text-center text-zinc-600 bg-[#141417] border-b border-r border-white/[0.05]">
                    {rIdx + 1}
                  </td>
                  {row.map((cell, cIdx) => {
                    const isNum = isNumericValue(diff.actual.columns[cIdx], cell);
                    return (
                      <td
                        key={cIdx}
                        className={`px-3 py-1 h-7 whitespace-nowrap border-b border-r border-white/[0.05] text-zinc-200 ${
                          isNum ? 'text-right tabular-nums' : 'text-left'
                        }`}
                      >
                        {cell === null ? (
                          <span className="text-zinc-600 italic">NULL</span>
                        ) : (
                          formatCellDisplay(diff.actual.columns[cIdx], cell)
                        )}
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        ) : (
          /* 2. WRONG ANSWER: Unified or Side-by-Side Diff */
          activeTab === 'diff' ? (
            diffLayoutVariant === 'side-by-side' ? (
              // Side-by-Side 2-Column Grid
              <div className="grid grid-cols-2 divide-x divide-white/[0.08] h-full min-w-[700px]">
                {/* Left: Your Output */}
                <div className="overflow-auto">
                  <div className="sticky top-0 z-20 bg-[#16161a] px-3 py-1 text-[11px] font-mono font-bold text-zinc-400 border-b border-white/[0.08]">
                    Your Output ({diff.actual.total_rows} rows)
                  </div>
                  <table className="text-xs font-mono border-collapse w-full">
                    <thead>
                      <tr>
                        <th className="sticky top-6 z-10 bg-[#18181c] text-zinc-500 font-medium px-2 py-1 text-center border-b border-r border-white/[0.08] select-none w-10">
                          #
                        </th>
                        {diff.actual.columns.map((c, i) => {
                          const isNum = isNumericValue(c, diff.actual.rows[0]?.[i]);
                          return (
                            <th
                              key={i}
                              className={`sticky top-6 z-10 bg-[#18181c] text-zinc-400 font-medium px-3 py-1.5 border-b border-r border-white/[0.08] select-none ${
                                isNum ? 'text-right' : 'text-left'
                              }`}
                            >
                              {c}
                            </th>
                          );
                        })}
                      </tr>
                    </thead>
                    <tbody>
                      {diff.actual.rows.map((row, rIdx) => {
                        const isRowMismatch = diff.diff_summary.mismatched_row_indices.includes(rIdx);
                        return (
                          <tr
                            key={rIdx}
                            className={`hover:bg-zinc-900/40 transition-colors ${
                              isRowMismatch ? 'bg-rose-950/20' : ''
                            }`}
                          >
                            <td className="px-2 py-1 h-7 text-center text-zinc-600 bg-[#141417] border-b border-r border-white/[0.05]">
                              {rIdx + 1}
                            </td>
                            {row.map((val, cIdx) => {
                              const cellMismatch = mismatchedCellsMap.get(`${rIdx}-${cIdx}`);
                              const isNum = isNumericValue(diff.actual.columns[cIdx], val);
                              return (
                                <td
                                  key={cIdx}
                                  className={`px-3 py-1 h-7 whitespace-nowrap border-b border-r border-white/[0.05] text-zinc-200 ${
                                    isNum ? 'text-right tabular-nums' : 'text-left'
                                  } ${
                                    cellMismatch
                                      ? 'bg-rose-500/15 text-rose-300 ring-1 ring-inset ring-rose-500/40 font-bold'
                                      : ''
                                  }`}
                                  title={cellMismatch ? `Error: ${cellMismatch.reason}` : undefined}
                                >
                                  {val === null ? (
                                    <span className="text-zinc-600 italic">NULL</span>
                                  ) : (
                                    formatCellDisplay(diff.actual.columns[cIdx], val)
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

                {/* Right: Expected Output */}
                <div className="overflow-auto">
                  <div className="sticky top-0 z-20 bg-[#16161a] px-3 py-1 text-[11px] font-mono font-bold text-zinc-400 border-b border-white/[0.08]">
                    Expected Output ({diff.expected.total_rows} rows)
                  </div>
                  <table className="text-xs font-mono border-collapse w-full">
                    <thead>
                      <tr>
                        <th className="sticky top-6 z-10 bg-[#18181c] text-zinc-500 font-medium px-2 py-1 text-center border-b border-r border-white/[0.08] select-none w-10">
                          #
                        </th>
                        {diff.expected.columns.map((c, i) => {
                          const isNum = isNumericValue(c, diff.expected.rows[0]?.[i]);
                          return (
                            <th
                              key={i}
                              className={`sticky top-6 z-10 bg-[#18181c] text-zinc-400 font-medium px-3 py-1.5 border-b border-r border-white/[0.08] select-none ${
                                isNum ? 'text-right' : 'text-left'
                              }`}
                            >
                              {c}
                            </th>
                          );
                        })}
                      </tr>
                    </thead>
                    <tbody>
                      {diff.expected.rows.map((row, rIdx) => (
                        <tr key={rIdx} className="hover:bg-zinc-900/40 transition-colors">
                          <td className="px-2 py-1 h-7 text-center text-zinc-600 bg-[#141417] border-b border-r border-white/[0.05]">
                            {rIdx + 1}
                          </td>
                          {row.map((val, cIdx) => {
                            const isNum = isNumericValue(diff.expected.columns[cIdx], val);
                            return (
                              <td
                                key={cIdx}
                                className={`px-3 py-1 h-7 whitespace-nowrap border-b border-r border-white/[0.05] text-zinc-200 ${
                                  isNum ? 'text-right tabular-nums' : 'text-left'
                                }`}
                              >
                                {val === null ? (
                                  <span className="text-zinc-600 italic">NULL</span>
                                ) : (
                                  formatCellDisplay(diff.expected.columns[cIdx], val)
                                )}
                              </td>
                            );
                          })}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            ) : (
              // Unified Spreadsheet Grid with Exact Cell Mismatch Highlighting
              <table className="text-xs font-mono border-collapse w-full">
                <thead>
                  <tr>
                    <th className="sticky top-0 z-10 bg-[#141417] text-zinc-500 font-medium px-2 py-1.5 text-center border-b border-r border-white/[0.08] select-none w-10">
                      #
                    </th>
                    {diff.actual.columns.map((col, cIdx) => {
                      const expCol = diff.expected.columns[cIdx];
                      const colMismatch = col.toLowerCase() !== expCol?.toLowerCase();
                      const isNum = isNumericValue(col, diff.actual.rows[0]?.[cIdx]);
                      return (
                        <th
                          key={cIdx}
                          className={`sticky top-0 z-10 bg-[#18181c] text-zinc-400 font-medium px-3 py-1.5 border-b border-r border-white/[0.08] select-none ${
                            isNum ? 'text-right' : 'text-left'
                          } ${colMismatch ? 'bg-rose-950/40 text-rose-300' : ''}`}
                        >
                          <div className={`flex items-center gap-1.5 ${isNum ? 'justify-end' : 'justify-start'}`}>
                            <span>{col}</span>
                            {colMismatch && (
                              <span className="text-[10px] text-rose-400 font-normal">
                                (expected: {expCol ?? 'None'})
                              </span>
                            )}
                          </div>
                        </th>
                      );
                    })}
                  </tr>
                </thead>
                <tbody>
                  {diff.actual.rows.map((row, rIdx) => {
                    const isRowMismatch = diff.diff_summary.mismatched_row_indices.includes(rIdx);
                    return (
                      <tr
                        key={rIdx}
                        className={`hover:bg-zinc-900/40 transition-colors ${
                          isRowMismatch ? 'bg-rose-950/20' : ''
                        }`}
                      >
                        <td className="px-2 py-1 h-7 text-center text-zinc-600 bg-[#141417] border-b border-r border-white/[0.05] font-bold">
                          {rIdx + 1}
                        </td>
                        {row.map((cell, cIdx) => {
                          const cellMismatch = mismatchedCellsMap.get(`${rIdx}-${cIdx}`);
                          const isNum = isNumericValue(diff.actual.columns[cIdx], cell);
                          return (
                            <td
                              key={cIdx}
                              className={`px-3 py-1 h-7 whitespace-nowrap border-b border-r border-white/[0.05] text-zinc-200 transition-colors ${
                                isNum ? 'text-right tabular-nums' : 'text-left'
                              } ${
                                cellMismatch
                                  ? 'bg-rose-500/15 text-rose-300 ring-1 ring-inset ring-rose-500/40 font-bold'
                                  : ''
                              }`}
                              title={
                                cellMismatch
                                  ? `Reason: ${cellMismatch.reason}\nActual: ${cellMismatch.actual_value}\nExpected: ${cellMismatch.expected_value}`
                                  : undefined
                              }
                            >
                              {cell === null ? (
                                <span className="text-zinc-600 italic">NULL</span>
                              ) : (
                                formatCellDisplay(diff.actual.columns[cIdx], cell)
                              )}
                              {cellMismatch && (
                                <span className="ml-2 text-[10px] text-rose-400 font-normal">
                                  → {String(cellMismatch.expected_value)}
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
            )
          ) : activeTab === 'actual' ? (
            /* TAB 2: YOUR OUTPUT */
            <table className="text-xs font-mono border-collapse w-full">
              <thead>
                <tr>
                  <th className="sticky top-0 z-10 bg-[#141417] text-zinc-500 font-medium px-2 py-1.5 text-center border-b border-r border-white/[0.08] select-none w-10">
                    #
                  </th>
                  {diff.actual.columns.map((c, i) => {
                    const isNum = isNumericValue(c, diff.actual.rows[0]?.[i]);
                    return (
                      <th
                        key={i}
                        className={`sticky top-0 z-10 bg-[#18181c] text-zinc-400 font-medium px-3 py-1.5 border-b border-r border-white/[0.08] select-none ${
                          isNum ? 'text-right' : 'text-left'
                        }`}
                      >
                        {c}
                      </th>
                    );
                  })}
                </tr>
              </thead>
              <tbody>
                {diff.actual.rows.map((row, rIdx) => (
                  <tr key={rIdx} className="hover:bg-zinc-900/40 transition-colors">
                    <td className="px-2 py-1 h-7 text-center text-zinc-600 bg-[#141417] border-b border-r border-white/[0.05]">
                      {rIdx + 1}
                    </td>
                    {row.map((cell, cIdx) => {
                      const isNum = isNumericValue(diff.actual.columns[cIdx], cell);
                      return (
                        <td
                          key={cIdx}
                          className={`px-3 py-1 h-7 whitespace-nowrap border-b border-r border-white/[0.05] text-zinc-200 ${
                            isNum ? 'text-right tabular-nums' : 'text-left'
                          }`}
                        >
                          {cell === null ? (
                            <span className="text-zinc-600 italic">NULL</span>
                          ) : (
                            formatCellDisplay(diff.actual.columns[cIdx], cell)
                          )}
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          ) : (
            /* TAB 3: EXPECTED OUTPUT */
            <table className="text-xs font-mono border-collapse w-full">
              <thead>
                <tr>
                  <th className="sticky top-0 z-10 bg-[#141417] text-zinc-500 font-medium px-2 py-1.5 text-center border-b border-r border-white/[0.08] select-none w-10">
                    #
                  </th>
                  {diff.expected.columns.map((c, i) => {
                    const isNum = isNumericValue(c, diff.expected.rows[0]?.[i]);
                    return (
                      <th
                        key={i}
                        className={`sticky top-0 z-10 bg-[#18181c] text-zinc-400 font-medium px-3 py-1.5 border-b border-r border-white/[0.08] select-none ${
                          isNum ? 'text-right' : 'text-left'
                        }`}
                      >
                        {c}
                      </th>
                    );
                  })}
                </tr>
              </thead>
              <tbody>
                {diff.expected.rows.map((row, rIdx) => (
                  <tr key={rIdx} className="hover:bg-zinc-900/40 transition-colors">
                    <td className="px-2 py-1 h-7 text-center text-zinc-600 bg-[#141417] border-b border-r border-white/[0.05]">
                      {rIdx + 1}
                    </td>
                    {row.map((cell, cIdx) => {
                      const isNum = isNumericValue(diff.expected.columns[cIdx], cell);
                      return (
                        <td
                          key={cIdx}
                          className={`px-3 py-1 h-7 whitespace-nowrap border-b border-r border-white/[0.05] text-zinc-200 ${
                            isNum ? 'text-right tabular-nums' : 'text-left'
                          }`}
                        >
                          {cell === null ? (
                            <span className="text-zinc-600 italic">NULL</span>
                          ) : (
                            formatCellDisplay(diff.expected.columns[cIdx], cell)
                          )}
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          )
        )}
      </div>
    </div>
  );
}
