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
import { Key, Link as LinkIcon, Network, Table as TableIcon } from 'lucide-react';

interface ErdDiagramModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  schema: SchemaMetadata;
}

// Custom Node for Rendering a Database Table
function TableNode({ data }: { data: { table: TableMetadata } }) {
  const { table } = data;
  return (
    <div className="w-64 rounded-lg border border-zinc-700 bg-zinc-900 text-zinc-200 shadow-xl overflow-hidden font-mono text-xs">
      <Handle type="target" position={Position.Top} className="!bg-blue-400 !w-2 !h-2" />
      <Handle type="source" position={Position.Bottom} className="!bg-emerald-400 !w-2 !h-2" />

      {/* Header */}
      <div className="bg-zinc-800 px-3 py-2 border-b border-zinc-700 flex items-center justify-between">
        <span className="font-bold text-white flex items-center gap-1.5">
          <TableIcon className="h-3.5 w-3.5 text-emerald-400" />
          {table.name}
        </span>
        {table.row_count_estimate && (
          <span className="text-[10px] text-zinc-400">~{table.row_count_estimate}r</span>
        )}
      </div>

      {/* Column list */}
      <div className="divide-y divide-zinc-800/80 p-1">
        {table.columns.map((col) => (
          <div key={col.name} className="px-2 py-1 flex items-center justify-between text-[11px]">
            <div className="flex items-center gap-1.5">
              {col.is_pk ? (
                <Key className="h-3 w-3 text-amber-400 shrink-0" />
              ) : col.is_fk ? (
                <LinkIcon className="h-3 w-3 text-blue-400 shrink-0" />
              ) : (
                <span className="w-3" />
              )}
              <span className={col.is_pk ? 'font-bold text-amber-300' : 'text-zinc-300'}>
                {col.name}
              </span>
            </div>
            <span className="text-zinc-500 text-[10px]">{col.type}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

const nodeTypes = {
  tableNode: TableNode,
};

// Compute Dagre automated graph layout
function getLayoutedElements(
  tables: TableMetadata[],
  direction = 'TB'
): { nodes: Node[]; edges: Edge[] } {
  const dagreGraph = new dagre.graphlib.Graph();
  dagreGraph.setDefaultEdgeLabel(() => ({}));

  const nodeWidth = 270;
  const nodeHeight = 220;

  dagreGraph.setGraph({ rankdir: direction, nodesep: 60, ranksep: 80 });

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
          style: { stroke: '#60a5fa', strokeWidth: 1.5 },
          label: `${col.name} → ${col.fk_ref.column}`,
          labelStyle: { fill: '#93c5fd', fontSize: 10, fontFamily: 'monospace' },
          labelBgStyle: { fill: '#18181b', fillOpacity: 0.9 },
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
      const { nodes: lNodes, edges: lEdges } = getLayoutedElements(schema.tables);
      setNodes(lNodes);
      setEdges(lEdges);
    }
  }, [open, schema.tables, setNodes, setEdges]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogHeader>
        <DialogTitle className="flex items-center gap-2">
          <Network className="h-5 w-5 text-blue-400" />
          Interactive Entity-Relationship Diagram (ERD)
        </DialogTitle>
        <DialogDescription>
          {schema.environment_name} • Visual Foreign Key mappings (PK → FK) computed with Dagre layout.
        </DialogDescription>
      </DialogHeader>

      <div className="w-full h-[70vh] rounded-xl border border-zinc-800 bg-zinc-950 overflow-hidden relative">
        <ReactFlow
          nodes={nodes}
          edges={edges}
          onNodesChange={onNodesChange}
          onEdgesChange={onEdgesChange}
          nodeTypes={nodeTypes}
          fitView
          minZoom={0.2}
          maxZoom={2}
          className="dark"
        >
          <Background variant={BackgroundVariant.Dots} gap={16} size={1} color="#3f3f46" />
          <Controls className="!bg-zinc-900 !border-zinc-800 !text-zinc-300" />
          <MiniMap
            className="!bg-zinc-900 !border-zinc-800"
            nodeColor="#3b82f6"
            maskColor="rgba(0, 0, 0, 0.7)"
          />
        </ReactFlow>
      </div>
    </Dialog>
  );
}
