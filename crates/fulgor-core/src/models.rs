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
