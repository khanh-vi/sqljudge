'use client';

import Link from 'next/link';
import { Play } from 'lucide-react';
import type { ResultSetDiff, SubmissionVerdict } from '@/types/fulgor';
import { VERDICT_CODE, VERDICT_LABEL } from '@/lib/ui';

type Cell = string | number | boolean | null;

export type ResultState =
  | { kind: 'idle' }
  | { kind: 'running'; mode: 'run' | 'submit'; current?: number; total?: number }
  | { kind: 'error'; message: string; loginHref?: string }
  | { kind: 'run'; diff: ResultSetDiff }
  /** Kỳ thi ẩn kết quả: bài đã nộp, chưa biết đúng hay sai. */
  | { kind: 'submitted'; submissionId: number }
  | {
      kind: 'submit';
      submissionId: number;
      verdict: SubmissionVerdict;
      passed: number;
      total: number;
      score: number;
      timeMs?: number;
      diff?: ResultSetDiff;
    };

const STATUS_TEXT: Record<ResultSetDiff['diff_summary']['status'], (d: ResultSetDiff) => string> = {
  AC: (d) => `Khớp toàn bộ ${d.expected.total_rows} dòng của kết quả mong đợi.`,
  WA_ROW_COUNT_MISMATCH: (d) =>
    `Số dòng không khớp: bạn trả về ${d.actual.total_rows} dòng, kết quả mong đợi có ${d.expected.total_rows} dòng.`,
  WA_COLUMN_MISMATCH: (d) =>
    `Cột không khớp: mong đợi ${d.expected.columns.length} cột (${d.expected.columns.join(', ')}), bạn trả về ${d.actual.columns.length} cột.`,
  WA_ORDER_MISMATCH: () => 'Dữ liệu đúng nhưng sai thứ tự dòng. Kiểm tra lại ORDER BY theo yêu cầu của đề.',
  WA_VALUE_MISMATCH: (d) => `Có ${d.diff_summary.mismatched_cells.length} ô sai giá trị (tô đỏ bên dưới).`,
};

function DataTable({
  columns, rows, total, caption, tone, badRows, badCells, badCols,
}: {
  columns: string[];
  rows: Cell[][];
  total: number;
  caption: string;
  tone?: 'ok' | 'bad';
  badRows?: Set<number>;
  badCells?: Map<string, string>;
  badCols?: Set<string>;
}) {
  return (
    <div>
      <div className={`caption ${tone ?? ''}`}>
        {caption}
        <span style={{ textTransform: 'none', fontWeight: 400 }}>
          {total > rows.length ? ` · hiện ${rows.length}/${total}` : ` · ${rows.length} dòng`}
        </span>
      </div>
      <div className="data-wrap">
        <table className="data-table">
          <thead><tr>{columns.map((c) => <th key={c} className={badCols?.has(c) ? 'diff' : undefined}>{c}</th>)}</tr></thead>
          <tbody>
            {rows.length === 0 && <tr><td className="muted" colSpan={Math.max(columns.length, 1)}>(không có dòng nào)</td></tr>}
            {rows.map((row, r) => (
              <tr key={r} className={badRows?.has(r) ? 'diff-row' : undefined}>
                {row.map((v, c) => {
                  const why = badCells?.get(`${r}:${c}`);
                  const cls = [typeof v === 'number' ? 'n' : '', why ? 'diff' : ''].filter(Boolean).join(' ') || undefined;
                  return (
                    <td key={c} className={cls} title={why}>
                      {v === null ? <span className="null">NULL</span> : String(v)}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

const REASON: Record<string, string> = {
  WRONG_VALUE: 'Sai giá trị',
  FLOAT_EPSILON_EXCEEDED: 'Lệch số thực quá sai số cho phép',
  NULL_MISMATCH: 'Sai NULL',
  WHITESPACE_OR_CASE: 'Khác khoảng trắng / chữ hoa-thường',
};

export function DiffDetail({ diff }: { diff: ResultSetDiff }) {
  const s = diff.diff_summary;
  const ok = s.status === 'AC';
  const badCells = new Map<string, string>();
  for (const c of s.mismatched_cells ?? []) {
    const expected = c.expected_value === undefined ? '' : ` · mong đợi: ${c.expected_value === null ? 'NULL' : String(c.expected_value)}`;
    badCells.set(`${c.row_index}:${c.col_index}`, `${REASON[c.reason] ?? c.reason}${expected}`);
  }
  const rowSet = new Set(s.mismatched_row_indices ?? []);
  const missingCols = new Set(diff.expected.columns.filter((c) => !diff.actual.columns.includes(c)));
  const extraCols = new Set(diff.actual.columns.filter((c) => !diff.expected.columns.includes(c)));

  return (
    <div className="test-detail">
      <div className="test-detail-head">
        {diff.dataset_name}{diff.is_public && <span className="badge">mẫu</span>}
        <span className={`verdict v-${ok ? 'AC' : 'WA'}`}>{ok ? 'AC' : 'WA'}</span>
        {diff.strict_order && <span className="muted small" style={{ fontWeight: 400 }}>Xét thứ tự dòng</span>}
      </div>
      <div className={`msg-line ${ok ? 'muted' : 'error'}`}>{STATUS_TEXT[s.status](diff)}</div>
      {s.hint_message && !ok && <div className="msg-line muted small">Gợi ý từ bộ chấm: {s.hint_message}</div>}
      {(s.missing_row_count > 0 || s.extra_row_count > 0) && (
        <div className="msg-line error small">
          {s.missing_row_count > 0 && <>Thiếu {s.missing_row_count} dòng. </>}
          {s.extra_row_count > 0 && <>Thừa {s.extra_row_count} dòng.</>}
        </div>
      )}
      <div className="compare">
        <DataTable
          columns={diff.actual.columns}
          rows={diff.actual.rows}
          total={diff.actual.total_rows}
          caption="Kết quả của bạn"
          badRows={s.status === 'WA_ROW_COUNT_MISMATCH' ? undefined : rowSet}
          badCells={badCells}
          badCols={extraCols}
        />
        {!ok && (
          <DataTable
            columns={diff.expected.columns}
            rows={diff.expected.rows}
            total={diff.expected.total_rows}
            caption="Kết quả mong đợi"
            tone="ok"
            badRows={s.status === 'WA_ROW_COUNT_MISMATCH' ? rowSet : undefined}
            badCols={missingCols}
          />
        )}
      </div>
    </div>
  );
}

export function ResultPanel({ state }: { state: ResultState }) {
  if (state.kind === 'idle') {
    return (
      <div className="result-empty">
        <div><Play />Chạy thử để xem bảng kết quả trên dữ liệu mẫu,<br />hoặc nộp bài để chấm trên toàn bộ test.</div>
      </div>
    );
  }
  if (state.kind === 'running') {
    return (
      <div className="judging">
        <span className="spinner" />
        {state.mode === 'run'
          ? 'Đang chạy trên dữ liệu mẫu…'
          : state.current && state.total
            ? `Đang chấm test ${state.current}/${state.total}…`
            : 'Đang chấm trên toàn bộ test…'}
      </div>
    );
  }
  if (state.kind === 'error') {
    return (
      <div className="verdict-banner v-RE" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: '.6rem' }}>
        <span className="title" style={{ fontSize: '1rem' }}>{state.message}</span>
        {state.loginHref && (
          <Link href={state.loginHref} className="btn btn-primary btn-sm">
            Đăng nhập →
          </Link>
        )}
      </div>
    );
  }
  if (state.kind === 'submitted') {
    return (
      <div className="verdict-banner v-PD" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: '.6rem' }}>
        <span className="title">Đã nộp bài</span>
        <span className="facts">
          <span>Kỳ thi này không hiện kết quả chấm cho đến khi kết thúc. Chỉ tính lần nộp cuối cùng của mỗi bài.</span>
        </span>
        <Link href={`/submissions/${state.submissionId}`}>Chi tiết →</Link>
      </div>
    );
  }
  if (state.kind === 'run' && state.diff.result_hidden) {
    const d = state.diff;
    return (
      <>
        <div className="verdict-banner v-PD">
          <span className="title">Đã chạy xong</span>
          <span className="facts">
            <span>{d.actual.total_rows} dòng</span>
            <span className="muted">Chạy thử · kỳ thi này không cho biết kết quả đúng hay sai</span>
          </span>
        </div>
        <div className="test-detail">
          <DataTable columns={d.actual.columns} rows={d.actual.rows} total={d.actual.total_rows} caption="Kết quả của bạn" />
        </div>
      </>
    );
  }
  if (state.kind === 'run') {
    const ok = state.diff.diff_summary.status === 'AC';
    const verdict: SubmissionVerdict = ok ? 'Accepted' : 'WrongAnswer';
    return (
      <>
        <div className={`verdict-banner v-${VERDICT_CODE[verdict]}`}>
          <span className="title">{VERDICT_LABEL[verdict]}</span>
          <span className="facts">
            <span>{state.diff.actual.total_rows} dòng</span>
            <span className="muted">Chạy thử · không tính điểm</span>
          </span>
        </div>
        <DiffDetail diff={state.diff} />
      </>
    );
  }
  const code = VERDICT_CODE[state.verdict];
  return (
    <>
      <div className={`verdict-banner v-${code}`}>
        <span className="title">{VERDICT_LABEL[state.verdict]}</span>
        <span className="facts">
          <span>{state.passed}/{state.total} test</span>
          {state.timeMs != null && <span>{state.timeMs} ms</span>}
          <span><strong>{state.score}</strong> điểm</span>
        </span>
        <Link href={`/submissions/${state.submissionId}`}>Chi tiết →</Link>
      </div>
      {state.total > 1 && (
        <div className="test-chips">
          {Array.from({ length: state.total }, (_, i) => {
            const pass = i < state.passed;
            return (
              <span key={i} className={`test-chip v-${pass ? 'AC' : 'WA'}`} title={pass ? 'Đúng' : 'Sai'}>
                <span className="dot" />Test {i + 1}{i === 0 ? ' · mẫu' : ''}
              </span>
            );
          })}
        </div>
      )}
      {state.diff && state.diff.diff_summary.status !== 'AC' && <DiffDetail diff={state.diff} />}
    </>
  );
}
