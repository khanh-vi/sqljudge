'use client';

import * as React from 'react';
import dynamic from 'next/dynamic';
import type { OnMount } from '@monaco-editor/react';
import type * as Monaco from 'monaco-editor';
import { SchemaMetadata, SqlDialect, ProblemMode } from '@/types/fulgor';
import { useSqlValidator } from '@/workers/use-sql-validator';
import { Badge } from '@/components/ui/badge';
import { AlertCircle, CheckCircle2, ShieldCheck, Terminal } from 'lucide-react';

// Dynamically import Monaco Editor to avoid SSR hydration issues
const Editor = dynamic(() => import('@monaco-editor/react'), { ssr: false });

interface SqlMonacoEditorProps {
  code: string;
  onChange: (value: string) => void;
  dialect: SqlDialect;
  mode: ProblemMode;
  schema: SchemaMetadata;
  allowedTables: string[];
  forbiddenKeywords: string[];
  onRunCode?: () => void;
  onSubmitCode?: () => void;
  editorRef?: React.MutableRefObject<Monaco.editor.IStandaloneCodeEditor | null>;
}

export function SqlMonacoEditor({
  code,
  onChange,
  dialect,
  mode,
  schema,
  allowedTables,
  forbiddenKeywords,
  onRunCode,
  onSubmitCode,
  editorRef: externalEditorRef,
}: SqlMonacoEditorProps) {
  const internalEditorRef = React.useRef<Monaco.editor.IStandaloneCodeEditor | null>(null);
  const monacoRef = React.useRef<typeof Monaco | null>(null);
  const [cursorPos, setCursorPos] = React.useState({ line: 1, col: 1 });

  // Web Worker AST & Syntax Validator
  const { markers, summary, isValidating } = useSqlValidator({
    sql: code,
    dialect,
    mode,
    allowedTables,
    forbiddenKeywords,
    debounceMs: 150,
  });

  // Apply Monaco markers whenever markers change
  React.useEffect(() => {
    if (internalEditorRef.current && monacoRef.current) {
      const model = internalEditorRef.current.getModel();
      if (model) {
        const monacoMarkers: Monaco.editor.IMarkerData[] = markers.map((m) => ({
          startLineNumber: m.startLineNumber,
          startColumn: m.startColumn,
          endLineNumber: m.endLineNumber,
          endColumn: m.endColumn,
          message: m.message,
          severity:
            m.severity === 'error'
              ? monacoRef.current!.MarkerSeverity.Error
              : m.severity === 'warning'
              ? monacoRef.current!.MarkerSeverity.Warning
              : monacoRef.current!.MarkerSeverity.Info,
        }));
        monacoRef.current.editor.setModelMarkers(model, 'fulgor-wasm', monacoMarkers);
      }
    }
  }, [markers]);

  // Handle Monaco Mount
  const handleEditorDidMount: OnMount = (editor, monaco) => {
    internalEditorRef.current = editor;
    if (externalEditorRef) externalEditorRef.current = editor;
    monacoRef.current = monaco;

    // Register Cursor Position Listener
    editor.onDidChangeCursorPosition((e) => {
      setCursorPos({ line: e.position.lineNumber, col: e.position.column });
    });

    // Bind Keyboard Shortcuts: Ctrl+Enter (Run) & Ctrl+Shift+Enter (Submit)
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter, () => {
      onRunCode?.();
    });
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.Enter, () => {
      onSubmitCode?.();
    });

    // Register Custom SQL Autocompletion Provider from SchemaMetadata
    monaco.languages.registerCompletionItemProvider('sql', {
      triggerCharacters: [' ', '.', '('],
      provideCompletionItems: (model, position) => {
        const word = model.getWordUntilPosition(position);
        const range = {
          startLineNumber: position.lineNumber,
          endLineNumber: position.lineNumber,
          startColumn: word.startColumn,
          endColumn: word.endColumn,
        };

        const suggestions: Monaco.languages.CompletionItem[] = [];

        // 1. Table suggestions
        schema.tables.forEach((table) => {
          suggestions.push({
            label: table.name,
            kind: monaco.languages.CompletionItemKind.Class,
            insertText: table.name,
            detail: `Table (${table.columns.length} columns)`,
            range,
          });

          // 2. Column suggestions
          table.columns.forEach((col) => {
            suggestions.push({
              label: `${col.name}`,
              kind: col.is_pk
                ? monaco.languages.CompletionItemKind.Field
                : monaco.languages.CompletionItemKind.Property,
              insertText: col.name,
              detail: `${table.name}.${col.name} : ${col.type}`,
              range,
            });
          });
        });

        // 3. Dialect-specific SQL keywords
        const dialectKeywords = [
          'SELECT', 'FROM', 'WHERE', 'JOIN', 'LEFT JOIN', 'INNER JOIN', 'ON',
          'GROUP BY', 'HAVING', 'ORDER BY', 'ASC', 'DESC', 'COUNT', 'SUM', 'AVG',
          'MIN', 'MAX', 'OVER', 'PARTITION BY', 'ROW_NUMBER()', 'RANK()',
          'DENSE_RANK()', 'COALESCE', 'CASE', 'WHEN', 'THEN', 'ELSE', 'END',
          'WITH', 'AS', 'DISTINCT',
        ];

        dialectKeywords.forEach((kw) => {
          suggestions.push({
            label: kw,
            kind: monaco.languages.CompletionItemKind.Keyword,
            insertText: kw,
            range,
          });
        });

        return { suggestions };
      },
    });
  };

  return (
    <div className="h-full flex flex-col bg-zinc-950 overflow-hidden">
      {/* Editor Content Area */}
      <div className="flex-1 relative">
        <Editor
          height="100%"
          defaultLanguage="sql"
          language="sql"
          theme="vs-dark"
          value={code}
          onChange={(val) => onChange(val || '')}
          onMount={handleEditorDidMount}
          options={{
            fontSize: 14,
            fontFamily: "'JetBrains Mono', Consolas, 'Fira Code', monospace",
            minimap: { enabled: false },
            lineNumbers: 'on',
            scrollBeyondLastLine: false,
            automaticLayout: true,
            tabSize: 2,
            lineHeight: 22,
            cursorBlinking: 'smooth',
            wordWrap: 'on',
            padding: { top: 14, bottom: 14 },
            renderLineHighlight: 'all',
          }}
        />
      </div>

      {/* Editor Status Bar (Linear x Supabase Style) */}
      <div className="h-7 border-t border-white/[0.07] bg-[#16161a] px-3 flex items-center justify-between text-[11px] font-mono text-zinc-400 select-none shrink-0">
        <div className="flex items-center gap-2.5">
          {summary.isValid ? (
            <span className="flex items-center gap-1 text-emerald-400">
              <span className="h-1.5 w-1.5 rounded-full bg-emerald-500 animate-pulse" />
              AST Valid
            </span>
          ) : (
            <span className="flex items-center gap-1 text-rose-400">
              <span className="h-1.5 w-1.5 rounded-full bg-rose-500" />
              Syntax/Security Issue
            </span>
          )}

          <span className="text-zinc-600">|</span>

          <span>{dialect.toUpperCase()}</span>

          {summary.referencedTables.length > 0 && (
            <>
              <span className="text-zinc-600">|</span>
              <span className="text-zinc-400 truncate max-w-[200px]">
                Tables: {summary.referencedTables.join(', ')}
              </span>
            </>
          )}

          {isValidating && (
            <span className="text-[10px] text-zinc-500">Checking...</span>
          )}
        </div>

        <div className="flex items-center gap-3">
          <span>
            Ln {cursorPos.line}, Col {cursorPos.col}
          </span>
          <span className="text-zinc-600">|</span>
          <span className="uppercase text-[10px] bg-zinc-900 px-1 rounded text-zinc-300">
            {mode}
          </span>
        </div>
      </div>
    </div>
  );
}
