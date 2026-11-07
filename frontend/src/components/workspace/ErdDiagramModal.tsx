'use client';

import * as React from 'react';
import {
  ReactFlow,
  MiniMap,
  Controls,
  Background,
  useNodesState,
  useEdgesState,
  Node,
  Edge,
  Position,
  Handle,
  BackgroundVariant,
} from '@xyflow/react';
import '@xyflow/react/dist/style.css';
import dagre from 'dagre';
import { SchemaMetadata, TableMetadata } from '@/types/fulgor';
import { Dialog, DialogHeader, DialogTitle, DialogDescription } from '@/components/ui/dialog';
import { KeyRound, Link2, Network, Table as TableIcon } from 'lucide-react';

interface ErdDiagramModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  schema: SchemaMetadata;
}

// Custom Supabase Studio-Style Database Table Node with Left-Right Handles
function DatabaseTableNode({ data, selected }: { data: { table: TableMetadata }; selected?: boolean }) {
  const { table } = data;
  return (
    <div
      className={`min-w-[240px] rounded-md border bg-[#16161a] text-zinc-200 shadow-2xl overflow-hidden font-mono text-xs transition-all ${
        selected ? 'border-amber-500 ring-2 ring-amber-500/30' : 'border-white/10'
      }`}
    >
      <Handle
        type="target"
        position={Position.Left}
        className="!bg-sky-400 !border-2 !border-[#16161a] !w-2.5 !h-2.5"
      />
      <Handle
        type="source"
        position={Position.Right}
        className="!bg-amber-400 !border-2 !border-[#16161a] !w-2.5 !h-2.5"
      />

      {/* Node Header Bar */}
      <div className="bg-zinc-800/80 px-3 py-1.5 border-b border-white/10 flex items-center justify-between">
        <span className="font-semibold text-zinc-100 flex items-center gap-1.5 truncate">
          <TableIcon className="h-3.5 w-3.5 text-amber-400 shrink-0" />
          <span className="truncate">{table.name}</span>
        </span>
        {table.row_count_estimate && (
          <span className="text-[10px] text-zinc-400 font-normal shrink-0">
            ~{table.row_count_estimate}r
          </span>
        )}
      </div>

      {/* Columns list */}
      <div className="divide-y divide-white/[0.04] p-1 bg-[#121215]">
        {table.columns.map((col) => (
          <div key={col.name} className="px-2.5 py-1 flex items-center justify-between text-[11px]">
            <div className="flex items-center gap-1.5 truncate pr-2">
              {col.is_pk ? (
                <span title="Primary Key">
                  <KeyRound className="h-3 w-3 text-amber-400 shrink-0" />
                </span>
              ) : col.is_fk ? (
                <span title="Foreign Key">
                  <Link2 className="h-3 w-3 text-sky-400 shrink-0" />
                </span>
              ) : (
                <span className="w-3" />
              )}
              <span className={`truncate ${col.is_pk ? 'font-bold text-amber-300' : 'text-zinc-300'}`}>
                {col.name}
              </span>
            </div>
            <span className="text-zinc-500 text-[10px] shrink-0">{col.type}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

const nodeTypes = {
  tableNode: DatabaseTableNode,
};

// Compute Dagre automated graph layout in Widescreen Horizontal direction (LR)
function getLayoutedElements(
  tables: TableMetadata[],
  direction = 'LR'
): { nodes: Node[]; edges: Edge[] } {
  const dagreGraph = new dagre.graphlib.Graph();
  dagreGraph.setDefaultEdgeLabel(() => ({}));

  const nodeWidth = 260;
  const nodeHeight = 200;

  // Horizontal widescreen layout: rankdir LR, ranksep 90, nodesep 40
  dagreGraph.setGraph({ rankdir: direction, nodesep: 40, ranksep: 90 });

  const nodes: Node[] = [];
  const edges: Edge[] = [];

  tables.forEach((table) => {
    dagreGraph.setNode(table.name, { width: nodeWidth, height: nodeHeight });

    nodes.push({
      id: table.name,
      type: 'tableNode',
      position: { x: 0, y: 0 },
      data: { table },
    });

    table.columns.forEach((col) => {
      if (col.is_fk && col.fk_ref) {
        const edgeId = `e-${table.name}-${col.name}-${col.fk_ref.table}`;
        edges.push({
          id: edgeId,
          source: col.fk_ref.table,
          target: table.name,
          animated: true,
          type: 'smoothstep',
          style: { stroke: '#52525b', strokeWidth: 1.5 },
          label: `${col.name} → ${col.fk_ref.column}`,
          labelStyle: { fill: '#d4d4d8', fontSize: 10, fontFamily: 'monospace' },
          labelBgStyle: { fill: '#16161a', fillOpacity: 0.95 },
          labelBgPadding: [6, 2],
          labelBgBorderRadius: 4,
        });
        dagreGraph.setEdge(col.fk_ref.table, table.name);
      }
    });
  });

  dagre.layout(dagreGraph);

  const layoutedNodes = nodes.map((node) => {
    const nodeWithPosition = dagreGraph.node(node.id);
    return {
      ...node,
      position: {
        x: nodeWithPosition.x - nodeWidth / 2,
        y: nodeWithPosition.y - nodeHeight / 2,
      },
    };
  });

  return { nodes: layoutedNodes, edges };
}

export function ErdDiagramModal({ open, onOpenChange, schema }: ErdDiagramModalProps) {
  const [nodes, setNodes, onNodesChange] = useNodesState<Node>([]);
  const [edges, setEdges, onEdgesChange] = useEdgesState<Edge>([]);

  React.useEffect(() => {
    if (open && schema.tables.length > 0) {
      const { nodes: lNodes, edges: lEdges } = getLayoutedElements(schema.tables, 'LR');
      setNodes(lNodes);
      setEdges(lEdges);
    }
  }, [open, schema.tables, setNodes, setEdges]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange} className="w-[95vw] max-w-[1680px] h-[88vh] flex flex-col p-4 sm:p-5">
      <DialogHeader>
        <DialogTitle className="flex items-center gap-2 font-mono text-zinc-100">
          <Network className="h-5 w-5 text-amber-400" />
          <span>Interactive Entity-Relationship Diagram (ERD)</span>
        </DialogTitle>
        <DialogDescription className="font-mono text-xs text-zinc-400">
          {schema.environment_name} • Widescreen PK → FK relational topology (LR) powered by Dagre.
        </DialogDescription>
      </DialogHeader>

      <div className="w-full flex-1 rounded-xl border border-white/10 bg-[#09090b] overflow-hidden relative shadow-2xl mt-2">
        <ReactFlow
          nodes={nodes}
          edges={edges}
          onNodesChange={onNodesChange}
          onEdgesChange={onEdgesChange}
          nodeTypes={nodeTypes}
          fitView
          fitViewOptions={{ padding: 0.12, minZoom: 0.55, maxZoom: 1.5 }}
          minZoom={0.3}
          maxZoom={2}
          className="dark"
        >
          <Background variant={BackgroundVariant.Dots} gap={16} size={1} color="#27272a" />
          <Controls className="!bg-[#16161a] !border-white/10 !text-zinc-300 !shadow-xl !rounded-md" />
          <MiniMap
            className="!bg-[#16161a] !border-white/10 !rounded-md"
            nodeColor="#f59e0b"
            maskColor="rgba(9, 9, 11, 0.8)"
          />
        </ReactFlow>
      </div>
    </Dialog>
  );
}
