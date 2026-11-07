'use client';

import * as React from 'react';
import { SchemaMetadata, TableMetadata } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  Table as TableIcon,
  Key,
  Link as LinkIcon,
  ChevronRight,
  ChevronDown,
  Search,
  Eye,
  Network,
  Copy,
} from 'lucide-react';
import { Dialog, DialogHeader, DialogTitle, DialogDescription } from '@/components/ui/dialog';

interface SchemaExplorerTabProps {
  schema: SchemaMetadata;
  onInsertIdentifier?: (identifier: string) => void;
  onOpenErdModal?: () => void;
}

export function SchemaExplorerTab({
  schema,
  onInsertIdentifier,
  onOpenErdModal,
}: SchemaExplorerTabProps) {
  const [search, setSearch] = React.useState('');
  const [collapsedTables, setCollapsedTables] = React.useState<Record<string, boolean>>({});
  const [previewTable, setPreviewTable] = React.useState<TableMetadata | null>(null);

  const toggleTable = (tableName: string) => {
    setCollapsedTables((prev) => ({
      ...prev,
      [tableName]: !prev[tableName],
    }));
  };

  const filteredTables = schema.tables.filter((t) => {
    if (!search.trim()) return true;
    const q = search.toLowerCase();
    const matchTableName = t.name.toLowerCase().includes(q);
    const matchColumn = t.columns.some((c) => c.name.toLowerCase().includes(q));
    return matchTableName || matchColumn;
  });

  return (
    <div className="h-full flex flex-col text-sm text-zinc-300">
      {/* Top Search & ERD Action Bar */}
      <div className="p-3 border-b border-zinc-800 space-y-2 bg-zinc-950/60 shrink-0">
        <div className="flex items-center justify-between gap-2">
          <div className="text-xs font-mono text-zinc-400 font-semibold truncate">
            {schema.environment_name}
          </div>
          {onOpenErdModal && (
            <Button
              size="sm"
              variant="outline"
              onClick={onOpenErdModal}
              className="h-7 text-xs gap-1.5 border-zinc-700 bg-zinc-900 hover:bg-zinc-800 text-zinc-200 cursor-pointer shrink-0"
            >
              <Network className="h-3.5 w-3.5 text-blue-400" />
              ERD Diagram
            </Button>
          )}
        </div>

        <div className="relative">
          <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
          <input
            type="text"
            placeholder="Filter tables or columns..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-zinc-800 bg-zinc-900/80 pl-8 pr-3 py-1 text-xs text-zinc-200 placeholder-zinc-500 focus:outline-none focus:border-zinc-600 font-mono"
          />
        </div>
      </div>

      {/* Tables & Columns Tree List */}
      <div className="flex-1 overflow-y-auto p-3 space-y-3">
        {filteredTables.map((table) => {
          const isCollapsed = collapsedTables[table.name];
          return (
            <div
              key={table.name}
              className="rounded-lg border border-zinc-800/90 bg-zinc-900/40 overflow-hidden"
            >
              {/* Table Header Bar */}
              <div className="flex items-center justify-between p-2.5 bg-zinc-900/80 hover:bg-zinc-800/60 transition-colors border-b border-zinc-800/50">
                <button
                  type="button"
                  onClick={() => toggleTable(table.name)}
                  className="flex items-center gap-2 text-left font-mono text-xs font-bold text-zinc-200 hover:text-white cursor-pointer"
                >
                  {isCollapsed ? (
                    <ChevronRight className="h-3.5 w-3.5 text-zinc-500" />
                  ) : (
                    <ChevronDown className="h-3.5 w-3.5 text-zinc-500" />
                  )}
                  <TableIcon className="h-3.5 w-3.5 text-emerald-400" />
                  <span>{table.name}</span>
                  {table.row_count_estimate && (
                    <span className="text-[10px] text-zinc-500 font-normal">
                      (~{table.row_count_estimate} rows)
                    </span>
                  )}
                </button>

                <div className="flex items-center gap-1">
                  {/* Click to insert table name */}
                  <button
                    type="button"
                    onClick={() => onInsertIdentifier?.(table.name)}
                    title="Insert table name into editor"
                    className="p-1 rounded text-zinc-400 hover:text-zinc-100 hover:bg-zinc-800 cursor-pointer"
                  >
                    <Copy className="h-3 w-3" />
                  </button>

                  {/* 5-row Sample preview button */}
                  {table.sample_rows && table.sample_rows.length > 0 && (
                    <button
                      type="button"
                      onClick={() => setPreviewTable(table)}
                      title="View sample rows"
                      className="flex items-center gap-1 text-[11px] font-mono text-zinc-400 hover:text-emerald-400 px-1.5 py-0.5 rounded hover:bg-zinc-800 cursor-pointer"
                    >
                      <Eye className="h-3 w-3" />
                      Sample
                    </button>
                  )}
                </div>
              </div>

              {/* Columns List */}
              {!isCollapsed && (
                <div className="divide-y divide-zinc-800/40">
                  {table.columns.map((col) => (
                    <div
                      key={col.name}
                      onClick={() => onInsertIdentifier?.(col.name)}
                      className="px-3 py-1.5 flex items-center justify-between text-xs font-mono hover:bg-zinc-800/40 transition-colors cursor-pointer group"
                    >
                      <div className="flex items-center gap-2">
                        {/* PK / FK Badge */}
                        {col.is_pk ? (
                          <span className="flex items-center gap-0.5 text-[10px] font-bold text-amber-400 bg-amber-500/10 px-1 rounded border border-amber-500/20" title="Primary Key">
                            <Key className="h-2.5 w-2.5" />
                            PK
                          </span>
                        ) : col.is_fk ? (
                          <span className="flex items-center gap-0.5 text-[10px] font-bold text-blue-400 bg-blue-500/10 px-1 rounded border border-blue-500/20" title={`Foreign Key: -> ${col.fk_ref?.table}.${col.fk_ref?.column}`}>
                            <LinkIcon className="h-2.5 w-2.5" />
                            FK
                          </span>
                        ) : (
                          <span className="w-6" />
                        )}

                        <span className="font-semibold text-zinc-300 group-hover:text-emerald-400 transition-colors">
                          {col.name}
                        </span>
                      </div>

                      <div className="flex items-center gap-2 text-right">
                        <span className="text-[11px] text-zinc-500 font-mono">
                          {col.type}
                        </span>
                        {!col.nullable && !col.is_pk && (
                          <span className="text-[9px] text-zinc-600 bg-zinc-800 px-1 py-0.2 rounded font-sans">
                            NOT NULL
                          </span>
                        )}
                        {col.is_fk && col.fk_ref && (
                          <span className="text-[10px] text-zinc-500 hidden sm:inline">
                            → {col.fk_ref.table}.{col.fk_ref.column}
                          </span>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </div>

      {/* DataLemur-Style 5-Row Sample Data Preview Modal */}
      {previewTable && (
        <Dialog open={Boolean(previewTable)} onOpenChange={() => setPreviewTable(null)}>
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 font-mono">
              <TableIcon className="h-4 w-4 text-emerald-400" />
              Sample Rows: {previewTable.name}
            </DialogTitle>
            <DialogDescription>
              First 5 rows from the public dataset. Useful for validating column names and data formats.
            </DialogDescription>
          </DialogHeader>

          <div className="mt-4 border border-zinc-800 rounded-lg overflow-x-auto max-h-[60vh]">
            <table className="w-full text-left border-collapse font-mono text-xs">
              <thead>
                <tr className="bg-zinc-900 border-b border-zinc-800 text-zinc-400">
                  {previewTable.columns.map((c) => (
                    <th key={c.name} className="p-2.5 font-semibold text-zinc-300 whitespace-nowrap">
                      {c.name}
                      <span className="block text-[10px] text-zinc-500 font-normal">
                        {c.type}
                      </span>
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-800">
                {previewTable.sample_rows?.map((row, rIdx) => (
                  <tr key={rIdx} className="hover:bg-zinc-900/50">
                    {row.map((val, cIdx) => (
                      <td key={cIdx} className="p-2.5 whitespace-nowrap text-zinc-300">
                        {val === null ? (
                          <span className="italic text-zinc-500">NULL</span>
                        ) : (
                          String(val)
                        )}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Dialog>
      )}
    </div>
  );
}
