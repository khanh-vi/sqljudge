'use client';

import * as React from 'react';
import dynamic from 'next/dynamic';
import type { OnMount } from '@monaco-editor/react';
import type * as Monaco from 'monaco-editor';
import type { AstMarker, SchemaMetadata } from '@/types/fulgor';

// Monaco được chép vào public/monaco/vs lúc dev/build (scripts/copy-monaco.mjs);
// không dùng CDN mặc định vì CSP chặn và phòng thi có thể không có mạng.
const Editor = dynamic(() => import('@monaco-editor/react').then((m) => {
  m.loader.config({ paths: { vs: '/monaco/vs' } });
  return m.default;
}), {
  ssr: false,
  loading: () => <div className="editor-loading">Đang tải trình soạn thảo…</div>,
});

const isDark = () => typeof document !== 'undefined' && document.documentElement.dataset.theme === 'dark';
const themeName = () => (isDark() ? 'sqlj-dark' : 'sqlj-light');

const KEYWORDS = [
  'SELECT', 'FROM', 'WHERE', 'JOIN', 'LEFT JOIN', 'INNER JOIN', 'ON', 'GROUP BY', 'HAVING', 'ORDER BY',
  'ASC', 'DESC', 'COUNT', 'SUM', 'AVG', 'MIN', 'MAX', 'OVER', 'PARTITION BY', 'ROW_NUMBER()', 'RANK()',
  'DENSE_RANK()', 'COALESCE', 'CASE', 'WHEN', 'THEN', 'ELSE', 'END', 'WITH', 'AS', 'DISTINCT',
];

interface SqlEditorProps {
  value: string;
  /** Tăng lên mỗi khi nội dung bị thay từ bên ngoài (nạp bản nháp, Làm lại, đổi loại SQL). */
  version: number;
  onChange: (value: string) => void;
  schema: SchemaMetadata | null;
  markers: AstMarker[];
  onRun: () => void;
  onSubmit: () => void;
}

/** Editor Monaco với màu khớp giao diện (sáng/tối), Ctrl+Enter chạy thử, Ctrl+Shift+Enter nộp bài. */
export function SqlEditor({ value, version, onChange, schema, markers, onRun, onSubmit }: SqlEditorProps) {
  const editorRef = React.useRef<Monaco.editor.IStandaloneCodeEditor | null>(null);
  const monacoRef = React.useRef<typeof Monaco | null>(null);
  const completionRef = React.useRef<Monaco.IDisposable | null>(null);
  // Giữ hàm mới nhất để phím tắt (đăng ký một lần) luôn gọi đúng bản hiện tại.
  const actions = React.useRef({ onRun, onSubmit });
  actions.current = { onRun, onSubmit };
  const schemaRef = React.useRef(schema);
  schemaRef.current = schema;
  const valueRef = React.useRef(value);
  valueRef.current = value;

  const handleMount: OnMount = (editor, monaco) => {
    editorRef.current = editor;
    monacoRef.current = monaco;
    if (editor.getValue() !== valueRef.current) editor.setValue(valueRef.current);

    monaco.editor.defineTheme('sqlj-dark', {
      base: 'vs-dark', inherit: true,
      rules: [
        { token: 'keyword', foreground: '6ee7b7', fontStyle: 'bold' },
        { token: 'string', foreground: '67e8f9' }, { token: 'number', foreground: 'fbbf24' },
        { token: 'comment', foreground: '6b7386', fontStyle: 'italic' },
      ],
      colors: {
        'editor.background': '#0e1117', 'editor.lineHighlightBackground': '#141822',
        'editorLineNumber.foreground': '#3d4558', 'editorGutter.background': '#0e1117',
      },
    });
    monaco.editor.defineTheme('sqlj-light', {
      base: 'vs', inherit: true,
      rules: [
        { token: 'keyword', foreground: '047857', fontStyle: 'bold' },
        { token: 'string', foreground: '0e7490' }, { token: 'number', foreground: 'b45309' },
        { token: 'comment', foreground: '8a91a3', fontStyle: 'italic' },
      ],
      colors: {
        'editor.background': '#ffffff', 'editor.lineHighlightBackground': '#f5f6fa',
        'editorLineNumber.foreground': '#b3b9c7',
      },
    });
    monaco.editor.setTheme(themeName());

    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter, () => actions.current.onRun());
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.Enter, () => actions.current.onSubmit());

    // Gợi ý tên bảng/cột của đề. Chỉ đăng ký một lần và gỡ khi rời trang (tránh gợi ý bị lặp).
    completionRef.current?.dispose();
    completionRef.current = monaco.languages.registerCompletionItemProvider('sql', {
      triggerCharacters: [' ', '.', '('],
      provideCompletionItems: (model, position) => {
        const word = model.getWordUntilPosition(position);
        const range = {
          startLineNumber: position.lineNumber, endLineNumber: position.lineNumber,
          startColumn: word.startColumn, endColumn: word.endColumn,
        };
        const suggestions: Monaco.languages.CompletionItem[] = [];
        for (const t of schemaRef.current?.tables ?? []) {
          suggestions.push({ label: t.name, kind: monaco.languages.CompletionItemKind.Class, insertText: t.name, detail: `Bảng · ${t.columns.length} cột`, range });
          for (const c of t.columns) {
            suggestions.push({ label: c.name, kind: monaco.languages.CompletionItemKind.Field, insertText: c.name, detail: `${t.name}.${c.name} : ${c.type}`, range });
          }
        }
        for (const kw of KEYWORDS) {
          suggestions.push({ label: kw, kind: monaco.languages.CompletionItemKind.Keyword, insertText: kw, range });
        }
        return { suggestions };
      },
    });
  };

  React.useEffect(() => () => completionRef.current?.dispose(), []);

  // Editor tự giữ nội dung khi gõ (không bị React ghi đè làm mất ký tự khi gõ nhanh);
  // chỉ thay nội dung khi bên ngoài yêu cầu.
  React.useEffect(() => {
    const editor = editorRef.current;
    if (editor && editor.getValue() !== valueRef.current) editor.setValue(valueRef.current);
  }, [version]);

  // Đổi theme editor khi người dùng bấm nút sáng/tối.
  React.useEffect(() => {
    const onTheme = () => monacoRef.current?.editor.setTheme(themeName());
    document.addEventListener('themechange', onTheme);
    return () => document.removeEventListener('themechange', onTheme);
  }, []);

  // Gạch đỏ dưới chỗ lỗi do bộ kiểm tra cú pháp phát hiện.
  React.useEffect(() => {
    const monaco = monacoRef.current;
    const model = editorRef.current?.getModel();
    if (!monaco || !model) return;
    monaco.editor.setModelMarkers(model, 'sql-lint', markers.map((m) => ({
      startLineNumber: m.startLineNumber, startColumn: m.startColumn,
      endLineNumber: m.endLineNumber, endColumn: m.endColumn, message: m.message,
      severity: m.severity === 'error' ? monaco.MarkerSeverity.Error
        : m.severity === 'warning' ? monaco.MarkerSeverity.Warning : monaco.MarkerSeverity.Info,
    })));
  }, [markers]);

  return (
    <Editor
      height="100%"
      language="sql"
      theme="vs"
      defaultValue={value}
      onChange={(v) => onChange(v ?? '')}
      onMount={handleMount}
      options={{
        fontFamily: "'JetBrains Mono', Consolas, monospace",
        fontSize: 14,
        lineHeight: 22,
        minimap: { enabled: false },
        automaticLayout: true,
        scrollBeyondLastLine: false,
        padding: { top: 12 },
        renderLineHighlight: 'line',
        overviewRulerLanes: 0,
        tabSize: 2,
        wordWrap: 'on',
      }}
    />
  );
}
