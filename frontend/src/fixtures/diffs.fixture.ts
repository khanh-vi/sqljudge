/**
 * Fulgor (輝煌) Canonical ResultSetDiff Fixtures
 * Comprehensive diff payloads covering AC and all WA failure scenarios
 */

import { ResultSetDiff } from '../types/fulgor';

export const diffAccepted: ResultSetDiff = {
  dataset_name: 'Public Test #1 (Sample Batch)',
  is_public: true,
  strict_order: true,
  actual: {
    columns: ['MAHV', 'HOTEN', 'DIEM_TB'],
    rows: [
      ['K1101', 'Nguyễn Văn A', 9.0],
      ['K1103', 'Hà Duy Lập', 8.5],
      ['K1201', 'Nguyễn Thị Kim Ngọc', 8.25],
      ['K1301', 'Lê Hà Vinh', 7.75],
    ],
    total_rows: 4,
  },
  expected: {
    columns: ['MAHV', 'HOTEN', 'DIEM_TB'],
    rows: [
      ['K1101', 'Nguyễn Văn A', 9.0],
      ['K1103', 'Hà Duy Lập', 8.5],
      ['K1201', 'Nguyễn Thị Kim Ngọc', 8.25],
      ['K1301', 'Lê Hà Vinh', 7.75],
    ],
    total_rows: 4,
  },
  diff_summary: {
    status: 'AC',
    mismatched_row_indices: [],
    mismatched_cells: [],
    missing_row_count: 0,
    extra_row_count: 0,
    hint_message: 'All 4 rows and columns matched reference dataset exactly.',
  },
};

export const diffWaRowCount: ResultSetDiff = {
  dataset_name: 'Public Test #1 (Sample Batch)',
  is_public: true,
  strict_order: false,
  actual: {
    columns: ['MAHV', 'HOTEN'],
    rows: [
      ['K1101', 'Nguyễn Văn A'],
      ['K1102', 'Trần Ngọc Hân'],
    ],
    total_rows: 2,
  },
  expected: {
    columns: ['MAHV', 'HOTEN'],
    rows: [
      ['K1101', 'Nguyễn Văn A'],
      ['K1102', 'Trần Ngọc Hân'],
      ['K1103', 'Hà Duy Lập'],
      ['K1201', 'Nguyễn Thị Kim Ngọc'],
    ],
    total_rows: 4,
  },
  diff_summary: {
    status: 'WA_ROW_COUNT_MISMATCH',
    mismatched_row_indices: [2, 3],
    mismatched_cells: [],
    missing_row_count: 2,
    extra_row_count: 0,
    hint_message: 'Row count mismatch: expected 4 rows, but your query returned 2 rows. Check your WHERE / HAVING filter.',
  },
};

export const diffWaColumn: ResultSetDiff = {
  dataset_name: 'Public Test #1 (Sample Batch)',
  is_public: true,
  strict_order: false,
  actual: {
    columns: ['MAHV', 'DIEM'],
    rows: [
      ['K1101', 9.0],
      ['K1102', 6.0],
    ],
    total_rows: 2,
  },
  expected: {
    columns: ['MAHV', 'HOTEN', 'DIEM'],
    rows: [
      ['K1101', 'Nguyễn Văn A', 9.0],
      ['K1102', 'Trần Ngọc Hân', 6.0],
    ],
    total_rows: 2,
  },
  diff_summary: {
    status: 'WA_COLUMN_MISMATCH',
    mismatched_row_indices: [],
    mismatched_cells: [],
    missing_row_count: 0,
    extra_row_count: 0,
    hint_message: 'Column mismatch: expected 3 columns [MAHV, HOTEN, DIEM] but received 2 columns [MAHV, DIEM]. Check SELECT projection.',
  },
};

export const diffWaOrder: ResultSetDiff = {
  dataset_name: 'Public Test #1 (Sample Batch)',
  is_public: true,
  strict_order: true,
  actual: {
    columns: ['MAHV', 'HOTEN', 'DIEM_TB'],
    rows: [
      ['K1301', 'Lê Hà Vinh', 7.75],
      ['K1201', 'Nguyễn Thị Kim Ngọc', 8.25],
      ['K1103', 'Hà Duy Lập', 8.5],
      ['K1101', 'Nguyễn Văn A', 9.0],
    ],
    total_rows: 4,
  },
  expected: {
    columns: ['MAHV', 'HOTEN', 'DIEM_TB'],
    rows: [
      ['K1101', 'Nguyễn Văn A', 9.0],
      ['K1103', 'Hà Duy Lập', 8.5],
      ['K1201', 'Nguyễn Thị Kim Ngọc', 8.25],
      ['K1301', 'Lê Hà Vinh', 7.75],
    ],
    total_rows: 4,
  },
  diff_summary: {
    status: 'WA_ORDER_MISMATCH',
    mismatched_row_indices: [0, 1, 2, 3],
    mismatched_cells: [],
    missing_row_count: 0,
    extra_row_count: 0,
    hint_message: 'Data content matches but row order is inverted or incorrect. Verify ORDER BY clause (ASC vs DESC).',
  },
};

export const diffWaValue: ResultSetDiff = {
  dataset_name: 'Public Test #1 (Sample Batch)',
  is_public: true,
  strict_order: true,
  actual: {
    columns: ['MAHV', 'HOTEN', 'DIEM_TB'],
    rows: [
      ['K1101', 'Nguyễn Văn A', 9.0],
      ['K1103', 'Ha Duy Lap', 8.499], // Cell [1,1] whitespace/diacritics, [1,2] float epsilon
      ['K1201', 'Nguyễn Thị Kim Ngọc', null], // Cell [2,2] null mismatch
      ['K1301', 'Lê Hà Vinh', 7.0], // Cell [3,2] wrong value
    ],
    total_rows: 4,
  },
  expected: {
    columns: ['MAHV', 'HOTEN', 'DIEM_TB'],
    rows: [
      ['K1101', 'Nguyễn Văn A', 9.0],
      ['K1103', 'Hà Duy Lập', 8.5],
      ['K1201', 'Nguyễn Thị Kim Ngọc', 8.25],
      ['K1301', 'Lê Hà Vinh', 7.75],
    ],
    total_rows: 4,
  },
  diff_summary: {
    status: 'WA_VALUE_MISMATCH',
    mismatched_row_indices: [1, 2, 3],
    mismatched_cells: [
      {
        row_index: 1,
        col_index: 1,
        reason: 'WHITESPACE_OR_CASE',
        actual_value: 'Ha Duy Lap',
        expected_value: 'Hà Duy Lập',
      },
      {
        row_index: 1,
        col_index: 2,
        reason: 'FLOAT_EPSILON_EXCEEDED',
        actual_value: 8.499,
        expected_value: 8.5,
      },
      {
        row_index: 2,
        col_index: 2,
        reason: 'NULL_MISMATCH',
        actual_value: null,
        expected_value: 8.25,
      },
      {
        row_index: 3,
        col_index: 2,
        reason: 'WRONG_VALUE',
        actual_value: 7.0,
        expected_value: 7.75,
      },
    ],
    missing_row_count: 0,
    extra_row_count: 0,
    hint_message: 'Value mismatch detected on 3 rows. Hover over red cells to inspect discrepancy reasons.',
  },
};
