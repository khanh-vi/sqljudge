/**
 * Fulgor (輝煌) WebAssembly AST Firewall & Syntax Validator Web Worker
 * Runs inside a dedicated browser Web Worker thread (< 0.5ms execution)
 * Provides graceful fallback to pure TypeScript lexer/validator if WASM is not yet built
 */

import {
  WorkerValidateRequest,
  WorkerValidateResponse,
  AstMarker,
  AstAnalysisSummary,
  SqlDialect,
  ProblemMode,
} from '../types/fulgor';

// Dialect-specific blacklists matching SPEC.md Section 2.2
const DIALECT_BANNED_KEYWORDS: Record<SqlDialect, string[]> = {
  mssql: [
    'xp_cmdshell',
    'sp_configure',
    'sp_oacreate',
    'openrowset',
    'opendatasource',
    'openquery',
    'waitfor',
    'shutdown',
    'kill',
    'dbcc',
    'bulk insert',
  ],
  postgres: [
    'pg_sleep',
    'pg_read_file',
    'pg_ls_dir',
    'lo_import',
    'lo_export',
    'copy',
    'dblink',
  ],
  mysql: [
    'sleep',
    'benchmark',
    'load_file',
    'into outfile',
    'into dumpfile',
  ],
  sqlite: [
    'attach',
    'detach',
    'pragma',
    'load_extension',
    'randomblob',
  ],
};

function fallbackValidate(
  sql: string,
  dialect: SqlDialect,
  mode: ProblemMode,
  allowedTables: string[],
  forbiddenKeywords: string[]
): { markers: AstMarker[]; summary: AstAnalysisSummary } {
  const markers: AstMarker[] = [];
  const lines = sql.split('\n');

  // 1. T-SQL 'GO' Batch Separator Check
  lines.forEach((line, index) => {
    const trimmed = line.trim();
    if (/^go(\s+\d+)?$/i.test(trimmed)) {
      markers.push({
        startLineNumber: index + 1,
        startColumn: 1,
        endLineNumber: index + 1,
        endColumn: trimmed.length + 1,
        message: "Không dùng 'GO' trong bài nộp: chỉ nộp một câu lệnh.",
        severity: 'error',
      });
    }
  });

  // 2. Dialect Banned Keywords & Security Firewall Check
  const bannedList = [...(DIALECT_BANNED_KEYWORDS[dialect] || []), ...forbiddenKeywords];
  const forbiddenUsed: string[] = [];

  lines.forEach((line, lineIndex) => {
    bannedList.forEach((kw) => {
      const regex = new RegExp(`\\b${kw}\\b`, 'gi');
      let match;
      while ((match = regex.exec(line)) !== null) {
        forbiddenUsed.push(kw);
        markers.push({
          startLineNumber: lineIndex + 1,
          startColumn: match.index + 1,
          endLineNumber: lineIndex + 1,
          endColumn: match.index + kw.length + 1,
          message: `Không được dùng từ khoá '${kw}' trong đề này.`,
          severity: 'error',
        });
      }
    });
  });

  // 3. Statement Mode Enforcement
  const cleanSql = sql
    .replace(/--.*$/gm, '')
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .trim();

  let statementType = 'UNKNOWN';
  if (/^select\b|^with\b/i.test(cleanSql)) {
    statementType = 'SELECT';
  } else if (/^insert\b/i.test(cleanSql)) {
    statementType = 'INSERT';
  } else if (/^update\b/i.test(cleanSql)) {
    statementType = 'UPDATE';
  } else if (/^delete\b/i.test(cleanSql)) {
    statementType = 'DELETE';
  }

  if (mode === 'query_only' && statementType !== 'SELECT' && cleanSql.length > 0) {
    markers.push({
      startLineNumber: 1,
      startColumn: 1,
      endLineNumber: 1,
      endColumn: 10,
      message: statementType === 'UNKNOWN'
        ? 'Câu lệnh phải bắt đầu bằng SELECT hoặc WITH.'
        : `Đề này chỉ nhận câu truy vấn (SELECT / WITH), không nhận ${statementType}.`,
      severity: 'error',
    });
  }

  if (mode === 'dml_mutation' && !['INSERT', 'UPDATE', 'DELETE'].includes(statementType) && cleanSql.length > 0) {
    markers.push({
      startLineNumber: 1,
      startColumn: 1,
      endLineNumber: 1,
      endColumn: 10,
      message: statementType === 'UNKNOWN'
        ? 'Câu lệnh phải bắt đầu bằng INSERT, UPDATE hoặc DELETE.'
        : `Đề này yêu cầu câu lệnh sửa dữ liệu (INSERT / UPDATE / DELETE), không nhận ${statementType}.`,
      severity: 'error',
    });
  }

  // 4. Table Extraction & Whitelist Validation
  // Tên CTE (WITH x AS (...), y AS (...)) không phải bảng thật, không đưa vào whitelist.
  const cteNames = new Set<string>();
  const cteRegex = /(?:\bwith(?:\s+recursive)?|,)\s+([a-zA-Z0-9_#]+)\s*(?:\([^)]*\)\s*)?as\s*\(/gi;
  let cteMatch;
  while ((cteMatch = cteRegex.exec(cleanSql)) !== null) {
    cteNames.add(cteMatch[1].toUpperCase());
  }

  // Bắt cả tên có schema / ngoặc (dbo.SANPHAM, [SANPHAM], "SANPHAM") và chỉ giữ phần tên bảng.
  const tableRegex = /(?:from|join|update|into)\s+((?:[\[\]"`a-zA-Z0-9_#]+\.)*[\[\]"`a-zA-Z0-9_#]+)/gi;
  const referencedTables: string[] = [];
  let tableMatch;

  while ((tableMatch = tableRegex.exec(cleanSql)) !== null) {
    const parts = tableMatch[1].split('.');
    const rawTable = parts[parts.length - 1].replace(/[\[\]"`]/g, '').toUpperCase();
    if (!rawTable || cteNames.has(rawTable)) continue;
    if (!referencedTables.includes(rawTable) && rawTable !== 'SELECT') {
      referencedTables.push(rawTable);
    }
  }

  if (cleanSql.length > 5 && referencedTables.length === 0 && statementType === 'SELECT') {
    markers.push({
      startLineNumber: 1,
      startColumn: 1,
      endLineNumber: 1,
      endColumn: cleanSql.length,
      message: 'Câu truy vấn phải lấy dữ liệu từ ít nhất một bảng của đề.',
      severity: 'warning',
    });
  }

  if (allowedTables.length > 0) {
    const allowedUpper = allowedTables.map((t) => t.toUpperCase());
    referencedTables.forEach((t) => {
      if (!allowedUpper.includes(t)) {
        markers.push({
          startLineNumber: 1,
          startColumn: 1,
          endLineNumber: 1,
          endColumn: 20,
          message: `Bảng '${t}' không có trong lược đồ của đề này.`,
          severity: 'error',
        });
      }
    });
  }

  const isValid = markers.filter((m) => m.severity === 'error').length === 0;

  return {
    markers,
    summary: {
      isValid,
      statementType,
      referencedTables,
      forbiddenKeywordsUsed: forbiddenUsed,
      dialect,
      mode,
    },
  };
}

self.onmessage = (e: MessageEvent<WorkerValidateRequest>) => {
  const { requestId, sql, dialect, mode, allowedTables, forbiddenKeywords } = e.data;

  // Run validation
  const { markers, summary } = fallbackValidate(
    sql,
    dialect,
    mode,
    allowedTables,
    forbiddenKeywords
  );

  const response: WorkerValidateResponse = {
    requestId,
    isValid: summary.isValid,
    markers,
    summary,
  };

  self.postMessage(response);
};
