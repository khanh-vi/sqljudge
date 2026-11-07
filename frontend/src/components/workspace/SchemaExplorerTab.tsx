'use client';

import * as React from 'react';
import { SchemaMetadata, TableMetadata } from '@/types/fulgor';
import {
  Table as TableIcon,
  KeyRound,
  Link2,
  ChevronRight,
  ChevronDown,
  Search,
  Eye,
  Network,
  Copy,
  Circle,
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
    <div className="h-full flex flex-col text-sm text-zinc-300 bg-[#121215]">
      {/* Top Search & ERD Action Bar (Supabase Studio Style) */}
      <div className="p-2.5 border-b border-white/[0.07] space-y-2 bg-[#16161a] shrink-0">
        <div className="flex items-center justify-between gap-2">
          <span className="text-[11px] font-mono text-zinc-400 font-bold truncate">
            {schema.environment_name}
          </span>
          {onOpenErdModal && (
            <button
              onClick={onOpenErdModal}
              className="flex items-center gap-1.5 px-2 py-1 rounded bg-[#121215] hover:bg-zinc-800 border border-white/[0.08] text-[11px] font-mono text-blue-400 cursor-pointer transition-colors shrink-0"
              title="Open full interactive ERD modal"
            >
              <Network className="h-3 w-3" />
              <span>ERD View</span>
            </button>
          )}
        </div>

        <div className="relative">
          <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
          <input
            type="text"
            placeholder="Search schema tables & columns..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-white/[0.08] bg-[#121215] pl-8 pr-3 py-1 text-xs text-zinc-200 placeholder-zinc-500 focus:outline-none focus:border-amber-500/50 font-mono transition-colors"
          />
        </div>
      </div>

      {/* Supabase-Style Schema Tree List */}
      <div className="flex-1 overflow-y-auto p-2 space-y-1.5">
        {filteredTables.map((table) => {
          const isCollapsed = collapsedTables[table.name];
          return (
            <div
              key={table.name}
              className="rounded-md border border-white/[0.06] bg-[#16161a]/70 overflow-hidden"
            >
              {/* Table Header Bar */}
              <div className="flex items-center justify-between py-1.5 px-2.5 bg-[#16161a] hover:bg-zinc-800/60 transition-colors border-b border-white/[0.05]">
                <button
                  type="button"
                  onClick={() => toggleTable(table.name)}
                  className="flex items-center gap-2 text-left font-mono text-xs font-bold text-zinc-200 hover:text-white cursor-pointer select-none truncate"
                >
                  {isCollapsed ? (
                    <ChevronRight className="h-3.5 w-3.5 text-zinc-500 shrink-0" />
                  ) : (
                    <ChevronDown className="h-3.5 w-3.5 text-zinc-500 shrink-0" />
                  )}
                  <TableIcon className="h-3.5 w-3.5 text-amber-400 shrink-0" />
                  <span className="truncate">{table.name}</span>
                  {table.row_count_estimate && (
                    <span className="text-[10px] text-zinc-500 font-normal shrink-0">
                      ~{table.row_count_estimate}r
                    </span>
                  )}
                </button>

                <div className="flex items-center gap-1 shrink-0">
                  {/* Subtle "Preview 5 rows" micro-button */}
                  {table.sample_rows && table.sample_rows.length > 0 && (
                    <button
                      type="button"
                      onClick={() => setPreviewTable(table)}
                      className="px-1.5 py-0.5 rounded text-[10px] font-mono font-medium text-zinc-400 hover:text-amber-400 hover:bg-zinc-800/80 border border-white/[0.06] transition-colors cursor-pointer"
                      title="Preview 5 rows in bottom drawer"
                    >
                      Preview 5 rows
                    </button>
                  )}

                  {/* Copy / Insert table name */}
                  <button
                    type="button"
                    onClick={() => onInsertIdentifier?.(table.name)}
                    title="Insert table identifier into SQL editor"
                    className="p-1 rounded text-zinc-500 hover:text-zinc-200 hover:bg-zinc-800 cursor-pointer"
                  >
                    <Copy className="h-3 w-3" />
                  </button>
                </div>
              </div>

              {/* Columns in 2-Column Aligned Grid */}
              {!isCollapsed && (
                <div className="divide-y divide-white/[0.04]">
                  {table.columns.map((col) => (
                    <div
                      key={col.name}
                      onClick={() => onInsertIdentifier?.(col.name)}
                      className="px-3 py-1 flex items-center justify-between text-xs font-mono hover:bg-zinc-800/40 transition-colors cursor-pointer group"
                      title="Click to insert column into SQL editor"
                    >
                      {/* Left: Key Icon + Column Name */}
                      <div className="flex items-center gap-2 truncate pr-2">
                        {col.is_pk ? (
                          <span title="Primary Key">
                            <KeyRound className="h-3 w-3 text-amber-400 shrink-0" />
                          </span>
                        ) : col.is_fk ? (
                          <span title={`Foreign Key -> ${col.fk_ref?.table}.${col.fk_ref?.column}`}>
                            <Link2 className="h-3 w-3 text-sky-400 shrink-0" />
                          </span>
                        ) : (
                          <Circle className="h-1.5 w-1.5 text-zinc-600 fill-zinc-600 ml-0.5 mr-1 shrink-0" />
                        )}

                        <span className="font-mono text-xs text-zinc-200 group-hover:text-amber-300 transition-colors truncate">
                          {col.name}
                        </span>
                      </div>

                      {/* Right: Data Type (NVARCHAR, INT) */}
                      <div className="flex items-center gap-1.5 shrink-0 text-right">
                        <span className="font-mono text-[11px] text-zinc-500">
                          {col.type}
                        </span>
                        {!col.nullable && !col.is_pk && (
                          <span className="text-[9px] text-zinc-600 bg-zinc-800/80 px-1 rounded font-sans">
                            NOT NULL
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

      {/* Supabase-Style Data Preview Drawer / Dialog */}
      {previewTable && (
        <Dialog open={Boolean(previewTable)} onOpenChange={() => setPreviewTable(null)}>
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2 font-mono text-zinc-100">
              <TableIcon className="h-4 w-4 text-amber-400" />
              <span>{previewTable.name}</span>
              <span className="text-xs text-zinc-500 font-normal">• 5-Row Data Sample</span>
            </DialogTitle>
            <DialogDescription className="font-mono text-xs text-zinc-400">
              Direct preview from public seed dataset. Use to verify column schemas and formatting.
            </DialogDescription>
          </DialogHeader>

          <div className="mt-4 border border-white/[0.08] rounded-lg overflow-x-auto max-h-[60vh] bg-[#09090b]">
            <table className="w-full text-left border-collapse font-mono text-xs">
              <thead>
                <tr className="bg-[#18181c] border-b border-white/[0.08] text-zinc-400">
                  <th className="p-2.5 w-10 text-center text-zinc-600 bg-[#141417] border-r border-white/[0.08]">#</th>
                  {previewTable.columns.map((c) => (
                    <th key={c.name} className="p-2.5 font-semibold text-zinc-300 whitespace-nowrap border-r border-white/[0.06] last:border-0">
                      <div className="flex items-center gap-1">
                        {c.is_pk && <KeyRound className="h-3 w-3 text-amber-400" />}
                        {c.is_fk && <Link2 className="h-3 w-3 text-sky-400" />}
                        <span>{c.name}</span>
                      </div>
                      <span className="block text-[10px] text-zinc-500 font-normal">
                        {c.type}
                      </span>
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody className="divide-y divide-white/[0.04]">
                {previewTable.sample_rows?.map((row, rIdx) => (
                  <tr key={rIdx} className="hover:bg-zinc-900/50 transition-colors">
                    <td className="p-2.5 text-center text-zinc-600 bg-[#141417]/60 border-r border-white/[0.06] font-bold">
                      {rIdx + 1}
                    </td>
                    {row.map((val, cIdx) => (
                      <td key={cIdx} className="p-2.5 whitespace-nowrap text-zinc-200 border-r border-white/[0.04] last:border-0">
                        {val === null ? (
                          <span className="italic text-zinc-600">NULL</span>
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
