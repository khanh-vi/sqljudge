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
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import {
  Play,
  Send,
  RotateCcw,
  Network,
  ArrowLeft,
  Sliders,
  ChevronLeft,
  ChevronRight,
  Clock,
  Pause,
  Wand2,
  FileText,
  Table as TableIcon,
  Maximize2,
} from 'lucide-react';

interface SqlWorkspaceShellProps {
  problem: Problem;
  schema: SchemaMetadata;
}

export function SqlWorkspaceShell({ problem, schema }: SqlWorkspaceShellProps) {
  const router = useRouter();
  const provider = getDataProvider();

  // Dialect state
  const [dialect, setDialect] = React.useState<SqlDialect>('mssql');
  const [code, setCode] = React.useState<string>(problem.starter_queries.mssql);

  // Left pane tab: 'statement' or 'schema'
  const [leftTab, setLeftTab] = React.useState<string>('statement');

  // ERD Modal open state
  const [isErdOpen, setIsErdOpen] = React.useState<boolean>(false);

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

  // 1. Dry Run Code (Ctrl+Enter)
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

  // 2. Submit Code (Ctrl+Shift+Enter) with live SSE progress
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
    <div className="h-screen w-screen flex flex-col bg-zinc-950 text-zinc-100 overflow-hidden font-sans select-none">
      {/* Top Workspace Header Bar (LeetCode IDE Style) */}
      <header className="h-12 border-b border-zinc-800 bg-zinc-950 px-3 flex items-center justify-between shrink-0">
        {/* Left: Back & Problem Switcher */}
        <div className="flex items-center gap-2">
          <Link
            href="/problems"
            className="flex items-center gap-1 text-xs font-mono text-zinc-400 hover:text-zinc-100 p-1.5 rounded-lg hover:bg-zinc-800 transition-colors"
            title="Return to Problemset"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            <span className="hidden sm:inline font-bold">Problems</span>
          </Link>

          {/* Quick Problem Next / Prev Switcher */}
          <div className="flex items-center gap-0.5 pl-1 border-l border-zinc-800">
            <Button
              variant="ghost"
              size="icon"
              disabled={!prevProblem}
              onClick={() => prevProblem && router.push(`/workspace/${prevProblem.slug}`)}
              className="h-7 w-7 text-zinc-400 hover:text-zinc-100 disabled:opacity-30 cursor-pointer"
              title={prevProblem ? `Previous: ${prevProblem.title}` : 'No previous problem'}
            >
              <ChevronLeft className="h-4 w-4" />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              disabled={!nextProblem}
              onClick={() => nextProblem && router.push(`/workspace/${nextProblem.slug}`)}
              className="h-7 w-7 text-zinc-400 hover:text-zinc-100 disabled:opacity-30 cursor-pointer"
              title={nextProblem ? `Next: ${nextProblem.title}` : 'No next problem'}
            >
              <ChevronRight className="h-4 w-4" />
            </Button>
          </div>

          <span className="font-mono text-xs font-bold text-zinc-300 bg-zinc-900 border border-zinc-800 px-2 py-0.5 rounded">
            {problem.code}
          </span>

          <h1 className="text-xs font-bold text-zinc-100 truncate max-w-xs hidden md:inline">
            {problem.title}
          </h1>

          <Badge
            variant={
              problem.difficulty === 'easy'
                ? 'success'
                : problem.difficulty === 'medium'
                ? 'warning'
                : 'danger'
            }
            className="text-[10px] py-0 capitalize font-mono hidden lg:inline-flex font-bold"
          >
            {problem.difficulty}
          </Badge>
        </div>

        {/* Center: Stopwatch / Practice Timer */}
        <div className="hidden md:flex items-center gap-2 bg-zinc-900/90 border border-zinc-800 px-3 py-1 rounded-full text-xs font-mono">
          <Clock className="h-3.5 w-3.5 text-zinc-400" />
          <span className="text-zinc-200 font-bold tabular-nums">{formattedTimer}</span>
          <button
            type="button"
            onClick={() => setIsTimerRunning(!isTimerRunning)}
            className="text-zinc-500 hover:text-zinc-300 ml-1 cursor-pointer"
            title={isTimerRunning ? 'Pause timer' : 'Resume timer'}
          >
            {isTimerRunning ? <Pause className="h-3 w-3" /> : <Play className="h-3 w-3" />}
          </button>
        </div>

        {/* Right Controls: Dialect, Format, ERD, Run, Submit */}
        <div className="flex items-center gap-2">
          {/* Dialect Switcher */}
          <div className="flex items-center bg-zinc-900 border border-zinc-800 rounded-lg p-0.5 text-xs font-mono">
            {(['mssql', 'postgres', 'mysql', 'sqlite'] as SqlDialect[]).map((d) => (
              <button
                key={d}
                type="button"
                onClick={() => handleDialectChange(d)}
                className={`px-2.5 py-1 rounded-md text-[11px] font-bold transition-all cursor-pointer uppercase ${
                  dialect === d
                    ? 'bg-zinc-800 text-emerald-400 shadow-xs'
                    : 'text-zinc-400 hover:text-zinc-200'
                }`}
              >
                {d === 'mssql' ? 'T-SQL' : d}
              </button>
            ))}
          </div>

          {/* Prettify Code */}
          <Button
            size="sm"
            variant="ghost"
            onClick={handleFormatCode}
            title="Prettify / Format SQL code"
            className="h-8 px-2 text-zinc-400 hover:text-zinc-100 hidden sm:flex cursor-pointer"
          >
            <Wand2 className="h-3.5 w-3.5" />
          </Button>

          {/* Reset Code */}
          <Button
            size="sm"
            variant="ghost"
            onClick={handleResetCode}
            title="Reset code to starter template"
            className="h-8 px-2 text-zinc-400 hover:text-zinc-100 cursor-pointer"
          >
            <RotateCcw className="h-3.5 w-3.5" />
          </Button>

          {/* ERD Diagram Modal Button */}
          <Button
            size="sm"
            variant="outline"
            onClick={() => setIsErdOpen(true)}
            className="h-8 text-xs gap-1.5 border-zinc-700 bg-zinc-900 hover:bg-zinc-800 text-zinc-200 cursor-pointer hidden lg:flex font-mono"
          >
            <Network className="h-3.5 w-3.5 text-blue-400" />
            ERD
          </Button>

          {/* A/B Test Variant Switcher */}
          <button
            type="button"
            onClick={() => setDiffVariant(diffVariant === 'tabs' ? 'side-by-side' : 'tabs')}
            title="A/B Experiment: Toggle Diff Layout Variant"
            className="hidden xl:flex items-center gap-1 text-[10px] font-mono px-2 py-1 rounded-lg border border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200 cursor-pointer"
          >
            <Sliders className="h-3 w-3 text-purple-400" />
            Diff: {diffVariant}
          </button>

          {/* Run Code Button (Ctrl+Enter) */}
          <Button
            size="sm"
            variant="secondary"
            onClick={handleRunCode}
            disabled={isRunning || isSubmitting}
            className="h-8 text-xs font-mono gap-1.5 font-bold bg-zinc-800 hover:bg-zinc-700 text-zinc-100 border border-zinc-700 cursor-pointer"
          >
            <Play className={`h-3.5 w-3.5 fill-current text-zinc-300 ${isRunning ? 'animate-spin' : ''}`} />
            Run
          </Button>

          {/* Submit Code Button (Ctrl+Shift+Enter) */}
          <Button
            size="sm"
            variant="success"
            onClick={handleSubmitCode}
            disabled={isRunning || isSubmitting}
            className="h-8 text-xs font-mono gap-1.5 font-bold cursor-pointer"
          >
            <Send className={`h-3.5 w-3.5 ${isSubmitting ? 'animate-pulse' : ''}`} />
            {isSubmitting ? 'Judging...' : 'Submit'}
          </Button>
        </div>
      </header>

      {/* Main 3-Pane Resizable Workspace */}
      <div className="flex-1 overflow-hidden">
        <PanelGroup direction="horizontal">
          {/* Left Pane: Statement & Schema Explorer */}
          <Panel defaultSize={38} minSize={25} className="flex flex-col border-r border-zinc-800 bg-zinc-950">
            {/* Tab Switcher */}
            <div className="h-9 border-b border-zinc-800 bg-zinc-900/60 px-3 flex items-center justify-between shrink-0">
              <Tabs value={leftTab} onValueChange={setLeftTab}>
                <TabsList className="bg-transparent h-7 p-0 gap-1">
                  <TabsTrigger value="statement" className="h-6 text-xs px-2.5 data-[state=active]:bg-zinc-800 font-semibold">
                    <FileText className="h-3 w-3 mr-1 text-zinc-400" />
                    Problem
                  </TabsTrigger>
                  <TabsTrigger value="schema" className="h-6 text-xs px-2.5 data-[state=active]:bg-zinc-800 font-semibold">
                    <TableIcon className="h-3 w-3 mr-1 text-emerald-400" />
                    Schema Explorer
                  </TabsTrigger>
                </TabsList>
              </Tabs>
              <span className="text-[10px] font-mono text-zinc-500">
                {schema.tables.length} Tables
              </span>
            </div>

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

          <PanelResizeHandle className="w-1.5 bg-zinc-900 hover:bg-emerald-500/50 transition-colors cursor-col-resize" />

          {/* Right Pane: Top Editor + Bottom ResultSet Diff */}
          <Panel defaultSize={62} minSize={35}>
            <PanelGroup direction="vertical">
              {/* Top-Right: Monaco SQL Editor */}
              <Panel defaultSize={55} minSize={30} className="border-b border-zinc-800">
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
              </Panel>

              <PanelResizeHandle className="h-1.5 bg-zinc-900 hover:bg-emerald-500/50 transition-colors cursor-row-resize" />

              {/* Bottom-Right: Visual ResultSet Diff Panel */}
              <Panel defaultSize={45} minSize={25}>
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
