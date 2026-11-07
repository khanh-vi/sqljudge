'use client';

import * as React from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { Panel, PanelGroup, PanelResizeHandle } from 'react-resizable-panels';
import type * as Monaco from 'monaco-editor';
import confetti from 'canvas-confetti';
import { Problem, SchemaMetadata, SqlDialect, ResultSetDiff, SubmissionProgressEvent } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { useExperiment } from '@/services/ab-testing';
import { mockProblems } from '@/fixtures/problems.fixture';
import { ProblemStatementTab } from './ProblemStatementTab';
import { SchemaExplorerTab } from './SchemaExplorerTab';
import { ErdDiagramModal } from './ErdDiagramModal';
import { SqlMonacoEditor } from './SqlMonacoEditor';
import { ResultSetDiffPanel } from './ResultSetDiffPanel';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import {
  Play,
  Send,
  RotateCcw,
  Network,
  ChevronLeft,
  ChevronRight,
  Clock,
  Pause,
  Wand2,
  FileText,
  Table as TableIcon,
  ChevronDown,
  Layers,
  Sparkles,
} from 'lucide-react';

interface SqlWorkspaceShellProps {
  problem: Problem;
  schema: SchemaMetadata;
}

const DIALECT_LABELS: Record<SqlDialect, string> = {
  mssql: 'MS SQL Server',
  postgres: 'PostgreSQL',
  mysql: 'MySQL',
  sqlite: 'SQLite',
};

export function SqlWorkspaceShell({ problem, schema }: SqlWorkspaceShellProps) {
  const router = useRouter();
  const provider = getDataProvider();

  // Dialect state (defaults to mssql)
  const [dialect, setDialect] = React.useState<SqlDialect>('mssql');
  const [code, setCode] = React.useState<string>(problem.starter_queries.mssql);

  // Left pane tab: 'statement' | 'schema'
  const [leftTab, setLeftTab] = React.useState<'statement' | 'schema'>('statement');

  // ERD Modal open state
  const [isErdOpen, setIsErdOpen] = React.useState<boolean>(false);

  // Problem selector dropdown
  const [isProblemPickerOpen, setIsProblemPickerOpen] = React.useState(false);

  // Execution states
  const [isRunning, setIsRunning] = React.useState<boolean>(false);
  const [isSubmitting, setIsSubmitting] = React.useState<boolean>(false);
  const [diff, setDiff] = React.useState<ResultSetDiff | null>(null);

  // LeetCode-style Practice Timer (Stopwatch)
  const [timerSeconds, setTimerSeconds] = React.useState(0);
  const [isTimerRunning, setIsTimerRunning] = React.useState(true);

  React.useEffect(() => {
    let interval: NodeJS.Timeout | null = null;
    if (isTimerRunning) {
      interval = setInterval(() => {
        setTimerSeconds((prev) => prev + 1);
      }, 1000);
    }
    return () => {
      if (interval) clearInterval(interval);
    };
  }, [isTimerRunning]);

  const formattedTimer = React.useMemo(() => {
    const mins = String(Math.floor(timerSeconds / 60)).padStart(2, '0');
    const secs = String(timerSeconds % 60).padStart(2, '0');
    return `${mins}:${secs}`;
  }, [timerSeconds]);

  // Editor ref
  const editorRef = React.useRef<Monaco.editor.IStandaloneCodeEditor | null>(null);

  // A/B Testing experiment state
  const { variant: diffVariant, setVariant: setDiffVariant } = useExperiment('workspace-diff-layout');

  // Navigation between problems
  const currentIndex = mockProblems.findIndex((p) => p.slug === problem.slug);
  const prevProblem = currentIndex > 0 ? mockProblems[currentIndex - 1] : null;
  const nextProblem = currentIndex < mockProblems.length - 1 ? mockProblems[currentIndex + 1] : null;

  // Handle dialect change
  const handleDialectChange = (newDialect: SqlDialect) => {
    setDialect(newDialect);
    setCode(problem.starter_queries[newDialect] || '');
  };

  // Reset code to starter template
  const handleResetCode = () => {
    setCode(problem.starter_queries[dialect] || '');
  };

  // Prettify / Auto-format SQL
  const handleFormatCode = () => {
    if (editorRef.current) {
      editorRef.current.getAction('editor.action.formatDocument')?.run();
    }
  };

  // Insert column/table identifier into Monaco at active cursor
  const handleInsertIdentifier = (identifier: string) => {
    if (editorRef.current) {
      const position = editorRef.current.getPosition();
      if (position) {
        editorRef.current.executeEdits('schema-insert', [
          {
            range: {
              startLineNumber: position.lineNumber,
              startColumn: position.column,
              endLineNumber: position.lineNumber,
              endColumn: position.column,
            },
            text: identifier,
          },
        ]);
        editorRef.current.focus();
      }
    }
  };

  // 1. Dry Run Code (Ctrl+Enter / ⌘↵)
  const handleRunCode = async () => {
    if (isRunning || isSubmitting) return;
    setIsRunning(true);
    try {
      const result = await provider.runQuery(problem.slug, dialect, code);
      setDiff(result);
      if (result.diff_summary.status === 'AC') {
        confetti({ particleCount: 60, spread: 70, origin: { y: 0.8 } });
      }
    } catch (err) {
      console.error('Run query failed', err);
    } finally {
      setIsRunning(false);
    }
  };

  // 2. Submit Code (Ctrl+Shift+Enter / ⌘⇧↵) with live SSE progress
  const handleSubmitCode = async () => {
    if (isRunning || isSubmitting) return;
    setIsSubmitting(true);
    try {
      const { submissionId } = await provider.submitQuery(problem.id, dialect, code);

      const unsubscribe = provider.subscribeSubmissionProgress(
        submissionId,
        (event: SubmissionProgressEvent) => {
          if (event.diff) {
            setDiff(event.diff);
          }
          if (event.verdict !== 'Judging' && event.verdict !== 'Pending') {
            setIsSubmitting(false);
            unsubscribe();
            if (event.verdict === 'Accepted') {
              confetti({ particleCount: 140, spread: 90, origin: { y: 0.7 } });
            }
          }
        }
      );
    } catch (err) {
      console.error('Submission failed', err);
      setIsSubmitting(false);
    }
  };

  return (
    <div className="h-dvh w-dvw overflow-hidden bg-[#09090b] flex flex-col select-none text-zinc-100 font-sans">
      {/* 1. Top Compact Header (h-11 / 44px) */}
      <header className="h-11 shrink-0 bg-[#09090b] border-b border-white/[0.07] px-3 flex items-center justify-between z-30">
        {/* Left: Brand mark, Breadcrumb & Problem Switcher */}
        <div className="flex items-center gap-2.5">
          <Link href="/" className="flex items-center gap-2 group">
            <div className="h-6 w-6 rounded-md bg-amber-500 text-black font-black flex items-center justify-center text-xs font-mono tracking-tighter shadow-xs">
              SJ
            </div>
          </Link>

          <span className="text-zinc-600">/</span>

          <Link
            href="/problems"
            className="text-xs font-mono text-zinc-400 hover:text-zinc-200 transition-colors"
          >
            Problems
          </Link>

          <span className="text-zinc-600">/</span>

          {/* Problem Selector Trigger & Quick Switcher */}
          <div className="relative">
            <button
              onClick={() => setIsProblemPickerOpen(!isProblemPickerOpen)}
              className="flex items-center gap-1.5 px-2 py-1 rounded-md bg-[#16161a] hover:bg-zinc-800 border border-white/[0.08] text-xs font-mono font-bold text-zinc-200 cursor-pointer transition-colors"
            >
              <span className="text-amber-400">{problem.code}</span>
              <span className="text-zinc-400 font-normal truncate max-w-[140px] sm:max-w-[200px]">
                {problem.title}
              </span>
              <ChevronDown className="h-3 w-3 text-zinc-500" />
            </button>

            {/* Problem Quick Drawer Dropdown */}
            {isProblemPickerOpen && (
              <>
                <div
                  className="fixed inset-0 z-40"
                  onClick={() => setIsProblemPickerOpen(false)}
                />
                <div className="absolute left-0 top-full mt-1.5 z-50 w-80 rounded-lg bg-[#16161a] border border-white/[0.1] shadow-2xl p-1.5 space-y-1">
                  <div className="px-2 py-1 text-[11px] font-mono text-zinc-400 font-semibold border-b border-white/[0.06]">
                    Select Problem ({mockProblems.length})
                  </div>
                  <div className="max-h-64 overflow-y-auto divide-y divide-white/[0.04]">
                    {mockProblems.map((p) => (
                      <button
                        key={p.id}
                        onClick={() => {
                          setIsProblemPickerOpen(false);
                          router.push(`/workspace/${p.slug}`);
                        }}
                        className={`w-full text-left px-2.5 py-1.5 rounded text-xs font-mono flex items-center justify-between hover:bg-zinc-800 transition-colors cursor-pointer ${
                          p.slug === problem.slug ? 'bg-zinc-800/80 text-amber-300 font-bold' : 'text-zinc-300'
                        }`}
                      >
                        <span className="truncate pr-2">
                          <span className="text-zinc-500 mr-1.5">{p.code}</span>
                          {p.title}
                        </span>
                        <span
                          className={`text-[10px] uppercase font-bold shrink-0 ${
                            p.difficulty === 'easy'
                              ? 'text-emerald-400'
                              : p.difficulty === 'medium'
                              ? 'text-amber-400'
                              : 'text-rose-400'
                          }`}
                        >
                          {p.difficulty}
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              </>
            )}
          </div>

          {/* Prev / Next Arrows */}
          <div className="flex items-center gap-0.5">
            <button
              disabled={!prevProblem}
              onClick={() => prevProblem && router.push(`/workspace/${prevProblem.slug}`)}
              className="p-1 rounded text-zinc-400 hover:text-zinc-100 disabled:opacity-25 transition-colors cursor-pointer"
              title={prevProblem ? `Previous: ${prevProblem.title}` : 'No previous problem'}
            >
              <ChevronLeft className="h-3.5 w-3.5" />
            </button>
            <button
              disabled={!nextProblem}
              onClick={() => nextProblem && router.push(`/workspace/${nextProblem.slug}`)}
              className="p-1 rounded text-zinc-400 hover:text-zinc-100 disabled:opacity-25 transition-colors cursor-pointer"
              title={nextProblem ? `Next: ${nextProblem.title}` : 'No next problem'}
            >
              <ChevronRight className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        {/* Center: Unified Action Pill Group */}
        <div className="flex items-center gap-1.5 bg-[#121215] border border-white/[0.08] p-0.5 rounded-lg shadow-xs">
          {/* Run Button */}
          <button
            type="button"
            onClick={handleRunCode}
            disabled={isRunning || isSubmitting}
            className="flex items-center gap-1.5 px-3 py-1 rounded-md text-xs font-mono font-medium bg-zinc-800 hover:bg-zinc-700 text-zinc-100 border border-white/10 transition-colors disabled:opacity-50 cursor-pointer"
            title="Dry-run against Public Test (Ctrl+Enter)"
          >
            <Play className={`h-3 w-3 fill-zinc-300 text-zinc-300 ${isRunning ? 'animate-spin' : ''}`} />
            <span>Run</span>
            <kbd className="hidden sm:inline text-[10px] text-zinc-400 bg-zinc-900 px-1 py-0.2 rounded font-sans ml-0.5">
              ⌘↵
            </kbd>
          </button>

          {/* Submit Button */}
          <button
            type="button"
            onClick={handleSubmitCode}
            disabled={isRunning || isSubmitting}
            className="flex items-center gap-1.5 px-3 py-1 rounded-md text-xs font-mono font-medium bg-emerald-600 hover:bg-emerald-500 text-white transition-colors disabled:opacity-50 cursor-pointer shadow-xs"
            title="Submit query for full evaluation (Ctrl+Shift+Enter)"
          >
            <Send className={`h-3 w-3 ${isSubmitting ? 'animate-pulse' : ''}`} />
            <span>{isSubmitting ? 'Judging...' : 'Submit'}</span>
            <kbd className="hidden sm:inline text-[10px] text-emerald-200 bg-emerald-700/60 px-1 py-0.2 rounded font-sans ml-0.5">
              ⌘⇧↵
            </kbd>
          </button>
        </div>

        {/* Right: Dialect Combobox, Timer, Layout Tools */}
        <div className="flex items-center gap-2">
          {/* Dialect Selector Combobox */}
          <div className="flex items-center bg-[#16161a] border border-white/[0.08] rounded-md px-1 py-0.5 text-xs font-mono">
            <select
              value={dialect}
              onChange={(e) => handleDialectChange(e.target.value as SqlDialect)}
              className="bg-transparent text-amber-400 text-xs font-mono font-semibold focus:outline-none cursor-pointer py-0.5 px-1"
            >
              <option value="mssql" className="bg-[#16161a] text-zinc-200">MS SQL Server (T-SQL)</option>
              <option value="postgres" className="bg-[#16161a] text-zinc-200">PostgreSQL</option>
              <option value="mysql" className="bg-[#16161a] text-zinc-200">MySQL 8.4</option>
              <option value="sqlite" className="bg-[#16161a] text-zinc-200">SQLite 3</option>
            </select>
          </div>

          {/* Practice Timer */}
          <div className="hidden lg:flex items-center gap-1.5 bg-[#16161a] border border-white/[0.07] px-2.5 py-1 rounded-md text-xs font-mono text-zinc-400">
            <Clock className="h-3 w-3 text-zinc-500" />
            <span className="text-zinc-200 font-bold tabular-nums">{formattedTimer}</span>
            <button
              onClick={() => setIsTimerRunning(!isTimerRunning)}
              className="text-zinc-500 hover:text-zinc-300 ml-0.5 cursor-pointer"
            >
              {isTimerRunning ? <Pause className="h-2.5 w-2.5" /> : <Play className="h-2.5 w-2.5" />}
            </button>
          </div>

          {/* Reset Starter Code */}
          <button
            onClick={handleResetCode}
            title="Reset code to default starter query"
            className="p-1.5 rounded-md hover:bg-[#16161a] text-zinc-400 hover:text-zinc-200 border border-transparent hover:border-white/[0.07] transition-colors cursor-pointer"
          >
            <RotateCcw className="h-3.5 w-3.5" />
          </button>

          {/* ERD Modal Button */}
          <button
            onClick={() => setIsErdOpen(true)}
            title="Open Entity-Relationship Diagram (ERD)"
            className="flex items-center gap-1 px-2 py-1 rounded-md bg-[#16161a] hover:bg-zinc-800 border border-white/[0.08] text-xs font-mono text-blue-400 cursor-pointer transition-colors"
          >
            <Network className="h-3.5 w-3.5" />
            <span className="hidden xl:inline text-zinc-300">ERD</span>
          </button>
        </div>
      </header>

      {/* 2. Bento Split-Pane Container (p-1.5 gap-1.5 flex-1 overflow-hidden) */}
      <div className="flex-1 p-1.5 overflow-hidden">
        <PanelGroup direction="horizontal">
          {/* Left Bento Island: Problem Description & Schema Explorer */}
          <Panel
            defaultSize={38}
            minSize={25}
            className="rounded-lg bg-[#121215] border border-white/[0.07] flex flex-col overflow-hidden shadow-xl"
          >
            {/* Panel Header (h-9 px-3 bg-[#16161a] border-b border-white/[0.07]) */}
            <div className="h-9 px-3 bg-[#16161a] border-b border-white/[0.07] flex items-center justify-between shrink-0">
              <div className="flex items-center gap-1 font-mono text-xs">
                <button
                  type="button"
                  onClick={() => setLeftTab('statement')}
                  className={`flex items-center gap-1.5 px-2.5 py-1 rounded text-xs transition-colors cursor-pointer ${
                    leftTab === 'statement'
                      ? 'bg-zinc-800 text-zinc-100 font-bold border border-white/[0.06]'
                      : 'text-zinc-400 hover:text-zinc-200'
                  }`}
                >
                  <FileText className="h-3 w-3 text-zinc-400" />
                  Description
                </button>
                <button
                  type="button"
                  onClick={() => setLeftTab('schema')}
                  className={`flex items-center gap-1.5 px-2.5 py-1 rounded text-xs transition-colors cursor-pointer ${
                    leftTab === 'schema'
                      ? 'bg-zinc-800 text-amber-300 font-bold border border-white/[0.06]'
                      : 'text-zinc-400 hover:text-zinc-200'
                  }`}
                >
                  <TableIcon className="h-3 w-3 text-amber-400" />
                  Database Schema
                </button>
              </div>

              <span className="text-[11px] font-mono text-zinc-500">
                {schema.tables.length} Tables
              </span>
            </div>

            {/* Left Body */}
            <div className="flex-1 overflow-hidden">
              {leftTab === 'statement' ? (
                <ProblemStatementTab problem={problem} dialect={dialect} />
              ) : (
                <SchemaExplorerTab
                  schema={schema}
                  onInsertIdentifier={handleInsertIdentifier}
                  onOpenErdModal={() => setIsErdOpen(true)}
                />
              )}
            </div>
          </Panel>

          {/* Resizable Gutter with Glowing Handle */}
          <PanelResizeHandle className="resizable-handle-horizontal" />

          {/* Right Bento Column */}
          <Panel defaultSize={62} minSize={35} className="flex flex-col">
            <PanelGroup direction="vertical">
              {/* Top-Right Bento Island: Monaco Editor */}
              <Panel
                defaultSize={55}
                minSize={30}
                className="rounded-lg bg-[#121215] border border-white/[0.07] flex flex-col overflow-hidden shadow-xl"
              >
                {/* Editor Panel Header Bar */}
                <div className="h-9 px-3 bg-[#16161a] border-b border-white/[0.07] flex items-center justify-between shrink-0">
                  <div className="flex items-center gap-2 font-mono text-xs text-zinc-400">
                    <span className="font-bold text-zinc-200">Editor</span>
                    <span className="text-zinc-600">•</span>
                    <span className="text-amber-400 uppercase text-[11px]">
                      {DIALECT_LABELS[dialect]}
                    </span>
                  </div>

                  <div className="flex items-center gap-2">
                    <button
                      onClick={handleFormatCode}
                      className="p-1 rounded text-zinc-500 hover:text-zinc-200 text-xs font-mono flex items-center gap-1 cursor-pointer"
                      title="Format SQL query (Prettify)"
                    >
                      <Wand2 className="h-3 w-3" />
                      <span className="text-[10px] hidden sm:inline">Format</span>
                    </button>
                  </div>
                </div>

                {/* Monaco Editor Container */}
                <div className="flex-1 overflow-hidden">
                  <SqlMonacoEditor
                    code={code}
                    onChange={setCode}
                    dialect={dialect}
                    mode={problem.mode}
                    schema={schema}
                    allowedTables={problem.allowed_tables}
                    forbiddenKeywords={problem.forbidden_ast_keywords}
                    onRunCode={handleRunCode}
                    onSubmitCode={handleSubmitCode}
                    editorRef={editorRef}
                  />
                </div>
              </Panel>

              {/* Vertical Resizable Gutter */}
              <PanelResizeHandle className="resizable-handle-vertical" />

              {/* Bottom-Right Bento Island: ResultSet Diff Spreadsheet */}
              <Panel
                defaultSize={45}
                minSize={25}
                className="rounded-lg bg-[#121215] border border-white/[0.07] flex flex-col overflow-hidden shadow-xl"
              >
                <ResultSetDiffPanel diff={diff} isRunning={isRunning || isSubmitting} />
              </Panel>
            </PanelGroup>
          </Panel>
        </PanelGroup>
      </div>

      {/* Interactive ERD Diagram Modal (React Flow + Dagre) */}
      <ErdDiagramModal
        open={isErdOpen}
        onOpenChange={setIsErdOpen}
        schema={schema}
      />
    </div>
  );
}
