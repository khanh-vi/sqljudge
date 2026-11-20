//! Structured ResultSetDiff builder for visual cell-by-cell grading feedback.

use fulgor_core::{
    CellMismatch, ColumnNameMode, DiffStatus, DiffSummary, DiffTableData, ProblemSpec,
    ResultSetDiff, Verdict,
};
use std::collections::BTreeMap;

const MAX_REPORTED_CELL_MISMATCHES: usize = 50;

fn to_diff_rows(rows: &[Vec<String>]) -> Vec<Vec<Option<String>>> {
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|cell| {
                    if cell == "NULL" {
                        None
                    } else {
                        Some(cell.clone())
                    }
                })
                .collect()
        })
        .collect()
}

fn columns_match(expected: &[String], actual: &[String], problem: &ProblemSpec) -> bool {
    if expected.len() != actual.len() {
        return false;
    }
    match problem.column_name_mode {
        ColumnNameMode::Ignore => true,
        ColumnNameMode::Match => expected
            .iter()
            .zip(actual.iter())
            .all(|(e, a)| e.eq_ignore_ascii_case(a)),
        ColumnNameMode::CaseSensitive => expected == actual,
    }
}

fn classify_cell_mismatch(
    actual: Option<&str>,
    expected: Option<&str>,
    float_epsilon: f64,
) -> Option<&'static str> {
    match (actual, expected) {
        (None, None) => None,
        (None, Some(_)) | (Some(_), None) => Some("NULL_MISMATCH"),
        (Some(a), Some(e)) => {
            if a == e {
                return None;
            }
            if let (Ok(fa), Ok(fe)) = (a.trim().parse::<f64>(), e.trim().parse::<f64>()) {
                if (fa - fe).abs() <= float_epsilon {
                    return None;
                }
                if (fa - fe).abs() <= (float_epsilon * 100.0).max(0.1) {
                    return Some("FLOAT_EPSILON_EXCEEDED");
                }
            }
            if a.trim().eq_ignore_ascii_case(e.trim()) {
                return Some("WHITESPACE_OR_CASE");
            }
            Some("WRONG_VALUE")
        }
    }
}

fn row_multiset_matches(
    expected_rows: &[Vec<Option<String>>],
    actual_rows: &[Vec<Option<String>>],
) -> bool {
    if expected_rows.len() != actual_rows.len() {
        return false;
    }
    let mut counts: BTreeMap<&[Option<String>], i64> = BTreeMap::new();
    for row in expected_rows {
        *counts.entry(row.as_slice()).or_insert(0) += 1;
    }
    for row in actual_rows {
        let entry = counts.entry(row.as_slice()).or_insert(0);
        *entry -= 1;
    }
    counts.values().all(|&c| c == 0)
}

/// Builds a frontend-compatible `ResultSetDiff` comparing actual and expected preview tables.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn build_result_set_diff(
    dataset_name: &str,
    is_public: bool,
    problem: &ProblemSpec,
    expected_columns: &[String],
    expected_rows_raw: &[Vec<String>],
    expected_total_rows: usize,
    actual_columns: &[String],
    actual_rows_raw: &[Vec<String>],
    actual_total_rows: usize,
    verdict: Verdict,
) -> ResultSetDiff {
    let expected_rows = to_diff_rows(expected_rows_raw);
    let actual_rows = to_diff_rows(actual_rows_raw);

    let missing_row_count = expected_total_rows.saturating_sub(actual_total_rows);
    let extra_row_count = actual_total_rows.saturating_sub(expected_total_rows);

    let (status, mismatched_row_indices, mismatched_cells, hint_message) = if verdict
        == Verdict::Accepted
    {
        (
            DiffStatus::AC,
            Vec::new(),
            Vec::new(),
            Some("Result set matched the reference output cleanly.".to_string()),
        )
    } else if !expected_columns.is_empty()
        && !columns_match(expected_columns, actual_columns, problem)
    {
        let hint = if expected_columns.len() != actual_columns.len() {
            format!(
                "Expected {} columns ({}) but received {} ({}).",
                expected_columns.len(),
                expected_columns.join(", "),
                actual_columns.len(),
                actual_columns.join(", ")
            )
        } else {
            format!(
                "Column names mismatch: expected [{}], actual [{}].",
                expected_columns.join(", "),
                actual_columns.join(", ")
            )
        };
        (
            DiffStatus::WA_COLUMN_MISMATCH,
            Vec::new(),
            Vec::new(),
            Some(hint),
        )
    } else if actual_total_rows != expected_total_rows {
        let hint = format!(
            "Row count mismatch: expected {expected_total_rows} rows, got {actual_total_rows}."
        );
        (
            DiffStatus::WA_ROW_COUNT_MISMATCH,
            Vec::new(),
            Vec::new(),
            Some(hint),
        )
    } else {
        let shared_rows = expected_rows.len().min(actual_rows.len());
        let mut bad_rows = Vec::new();
        let mut bad_cells = Vec::new();

        for row_idx in 0..shared_rows {
            let exp_row = &expected_rows[row_idx];
            let act_row = &actual_rows[row_idx];
            let cols = exp_row.len().min(act_row.len());
            let mut row_has_diff = exp_row.len() != act_row.len();

            for col_idx in 0..cols {
                let a = act_row[col_idx].as_deref();
                let e = exp_row[col_idx].as_deref();
                if let Some(reason) = classify_cell_mismatch(a, e, problem.float_epsilon) {
                    row_has_diff = true;
                    if bad_cells.len() < MAX_REPORTED_CELL_MISMATCHES {
                        bad_cells.push(CellMismatch {
                            row_index: row_idx,
                            col_index: col_idx,
                            reason: reason.to_string(),
                            actual_value: act_row[col_idx].clone(),
                            expected_value: exp_row[col_idx].clone(),
                        });
                    }
                }
            }

            if row_has_diff {
                bad_rows.push(row_idx);
            }
        }

        if problem.strict_order
            && !bad_rows.is_empty()
            && row_multiset_matches(&expected_rows, &actual_rows)
        {
            (
                DiffStatus::WA_ORDER_MISMATCH,
                bad_rows,
                bad_cells,
                Some(
                    "Returned rows have the right values, but the row ordering does not match ORDER BY requirements."
                        .to_string(),
                ),
            )
        } else {
            let hint = if bad_cells.is_empty() {
                "Row content differed from reference output.".to_string()
            } else {
                format!(
                    "Found {} cell mismatch(es) across {} preview row(s).",
                    bad_cells.len(),
                    bad_rows.len()
                )
            };
            (
                DiffStatus::WA_VALUE_MISMATCH,
                bad_rows,
                bad_cells,
                Some(hint),
            )
        }
    };

    ResultSetDiff {
        dataset_name: dataset_name.to_string(),
        is_public,
        strict_order: problem.strict_order,
        actual: DiffTableData {
            columns: actual_columns.to_vec(),
            rows: actual_rows,
            total_rows: actual_total_rows,
        },
        expected: DiffTableData {
            columns: expected_columns.to_vec(),
            rows: expected_rows,
            total_rows: expected_total_rows,
        },
        diff_summary: DiffSummary {
            status,
            mismatched_row_indices,
            mismatched_cells,
            missing_row_count,
            extra_row_count,
            hint_message,
        },
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn builds_accepted_diff() {
        let prob = ProblemSpec::default();
        let cols = vec!["id".to_string(), "name".to_string()];
        let rows = vec![vec!["1".to_string(), "Alice".to_string()]];
        let diff = build_result_set_diff(
            "Public #1",
            true,
            &prob,
            &cols,
            &rows,
            1,
            &cols,
            &rows,
            1,
            Verdict::Accepted,
        );
        assert_eq!(diff.diff_summary.status, DiffStatus::AC);
        assert!(diff.diff_summary.mismatched_cells.is_empty());
    }

    #[test]
    fn builds_column_and_row_count_mismatches() {
        let prob = ProblemSpec::default();
        let exp_cols = vec!["id".to_string(), "name".to_string()];
        let act_cols = vec!["id".to_string()];
        let col_diff = build_result_set_diff(
            "Public #1",
            true,
            &prob,
            &exp_cols,
            &[],
            1,
            &act_cols,
            &[],
            1,
            Verdict::WrongAnswer,
        );
        assert_eq!(col_diff.diff_summary.status, DiffStatus::WA_COLUMN_MISMATCH);

        let row_diff = build_result_set_diff(
            "Public #1",
            true,
            &prob,
            &exp_cols,
            &[vec!["1".to_string(), "Alice".to_string()]],
            2,
            &exp_cols,
            &[vec!["1".to_string(), "Alice".to_string()]],
            1,
            Verdict::WrongAnswer,
        );
        assert_eq!(
            row_diff.diff_summary.status,
            DiffStatus::WA_ROW_COUNT_MISMATCH
        );
        assert_eq!(row_diff.diff_summary.missing_row_count, 1);
    }

    #[test]
    fn builds_order_and_cell_value_mismatches() {
        let prob = ProblemSpec {
            strict_order: true,
            ..Default::default()
        };
        let cols = vec!["id".to_string(), "val".to_string()];
        let exp_rows = vec![
            vec!["1".to_string(), "10.00".to_string()],
            vec!["2".to_string(), "NULL".to_string()],
        ];
        let reordered = vec![
            vec!["2".to_string(), "NULL".to_string()],
            vec!["1".to_string(), "10.00".to_string()],
        ];

        let order_diff = build_result_set_diff(
            "Public #1",
            true,
            &prob,
            &cols,
            &exp_rows,
            2,
            &cols,
            &reordered,
            2,
            Verdict::WrongAnswer,
        );
        assert_eq!(
            order_diff.diff_summary.status,
            DiffStatus::WA_ORDER_MISMATCH
        );

        let value_bad = vec![
            vec!["1".to_string(), "10.00".to_string()],
            vec!["2".to_string(), "99.00".to_string()],
        ];
        let val_diff = build_result_set_diff(
            "Public #1",
            true,
            &prob,
            &cols,
            &exp_rows,
            2,
            &cols,
            &value_bad,
            2,
            Verdict::WrongAnswer,
        );
        assert_eq!(val_diff.diff_summary.status, DiffStatus::WA_VALUE_MISMATCH);
        assert_eq!(val_diff.diff_summary.mismatched_row_indices, vec![1]);
        assert_eq!(
            val_diff.diff_summary.mismatched_cells[0].reason,
            "NULL_MISMATCH"
        );
    }
}
