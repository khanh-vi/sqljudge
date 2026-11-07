//! Core domain models and evaluation specifications.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::dialect::Dialect;
use crate::verdict::Verdict;

/// Mode of problem execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemMode {
    /// Read-only queries (SELECT / CTEs only).
    QueryOnly,
    /// Data modification operations (INSERT / UPDATE / DELETE on isolated temp tables).
    DmlMutation,
}

/// Scoring rules for contests and problem evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScoringRule {
    /// ICPC scoring: binary AC with time penalty.
    Icpc,
    /// IOI scoring: subtask weights and partial scores.
    Ioi,
}

/// 3-Tier Role-Based Access Control hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    Member,
    Subadmin,
    Admin,
}

impl UserRole {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::Subadmin => "subadmin",
            Self::Admin => "admin",
        }
    }

    #[must_use]
    pub const fn is_admin(self) -> bool {
        matches!(self, Self::Admin)
    }

    #[must_use]
    pub const fn is_subadmin_or_higher(self) -> bool {
        matches!(self, Self::Subadmin | Self::Admin)
    }
}

/// Diff status indicating the exact discrepancy between actual and expected results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(non_camel_case_types)]
pub enum DiffStatus {
    AC,
    WA_ROW_COUNT_MISMATCH,
    WA_COLUMN_MISMATCH,
    WA_ORDER_MISMATCH,
    WA_VALUE_MISMATCH,
}

/// Exact coordinate and rationale for a cell mismatch in public diffs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellMismatch {
    pub row_index: usize,
    pub col_index: usize,
    pub reason: String,
    pub actual_value: Option<String>,
    pub expected_value: Option<String>,
}

/// Table preview data for diff visualization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiffTableData {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub total_rows: usize,
}

/// Summary breakdown of differences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiffSummary {
    pub status: DiffStatus,
    pub mismatched_row_indices: Vec<usize>,
    pub mismatched_cells: Vec<CellMismatch>,
    pub missing_row_count: usize,
    pub extra_row_count: usize,
    pub hint_message: Option<String>,
}

/// Full result set diff structure matching frontend contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResultSetDiff {
    pub dataset_name: String,
    pub is_public: bool,
    pub strict_order: bool,
    pub actual: DiffTableData,
    pub expected: DiffTableData,
    pub diff_summary: DiffSummary,
}

/// Problem evaluation specification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemSpec {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub mode: ProblemMode,
    pub strict_order: bool,
    pub case_sensitive_cols: bool,
    pub trim_trailing_space: bool,
    pub float_epsilon: f64,
    pub time_limit_ms: u64,
    pub max_rows_limit: usize,
    pub allowed_tables: Vec<String>,
    pub forbidden_ast_keywords: Vec<String>,
    pub solution_queries: HashMap<String, String>,
    pub verification_queries: Option<HashMap<String, String>>,
}

impl Default for ProblemSpec {
    fn default() -> Self {
        Self {
            id: 0,
            slug: "default-problem".to_string(),
            title: "Default Problem".to_string(),
            mode: ProblemMode::QueryOnly,
            strict_order: false,
            case_sensitive_cols: false,
            trim_trailing_space: true,
            float_epsilon: 1e-6,
            time_limit_ms: 2000,
            max_rows_limit: 100_000,
            allowed_tables: Vec::new(),
            forbidden_ast_keywords: Vec::new(),
            solution_queries: HashMap::new(),
            verification_queries: None,
        }
    }
}

/// Problem dataset / testcase specification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetSpec {
    pub id: i64,
    pub problem_id: i64,
    pub dialect: Dialect,
    pub schema_namespace: String,
    pub is_public: bool,
    pub weight_score: i32,
    pub ddl_script: String,
    pub seed_script: String,
    pub expected_columns: Vec<String>,
    pub expected_row_count: usize,
    pub expected_hashes: Vec<u64>,
    pub expected_preview: Option<Vec<Vec<String>>>,
}

/// Two-tier verification output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationOutput {
    pub verdict: Verdict,
    pub matched: bool,
    pub actual_row_count: usize,
    pub actual_columns: Vec<String>,
    pub actual_preview: Option<Vec<Vec<String>>>,
    pub execution_time_ms: u64,
    pub message: Option<String>,
}

impl VerificationOutput {
    #[must_use]
    pub fn accepted(
        actual_row_count: usize,
        actual_columns: Vec<String>,
        preview: Option<Vec<Vec<String>>>,
        execution_time_ms: u64,
    ) -> Self {
        Self {
            verdict: Verdict::Accepted,
            matched: true,
            actual_row_count,
            actual_columns,
            actual_preview: preview,
            execution_time_ms,
            message: None,
        }
    }

    #[must_use]
    pub fn wrong_answer(
        actual_row_count: usize,
        actual_columns: Vec<String>,
        preview: Option<Vec<Vec<String>>>,
        execution_time_ms: u64,
        message: Option<String>,
    ) -> Self {
        Self {
            verdict: Verdict::WrongAnswer,
            matched: false,
            actual_row_count,
            actual_columns,
            actual_preview: preview,
            execution_time_ms,
            message,
        }
    }
}
