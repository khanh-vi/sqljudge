//! # Fulgor Core
//!
//! Shared domain primitives, configuration models, verdicts, and zero-allocation
//! canonicalization utilities for the Fulgor SQL Online Judge engine.

pub mod canonical;
pub mod dialect;
pub mod error;
pub mod models;
pub mod verdict;

pub use canonical::{
    canonical_numeric, canonical_numeric_i128, canonicalize_f64, canonicalize_i128,
    canonicalize_str, format_canonical_date, format_canonical_datetime, format_canonical_time,
    normalize_iso_date,
};
pub use dialect::{Dialect, Dialect as SqlDialect};
pub use error::FulgorError;
pub use models::{
    CellMismatch, ColumnNameMode, DatasetSpec, DiffStatus, DiffSummary, DiffTableData, ProblemMode,
    ProblemSpec, ReferenceOutput, ResultSetDiff, ScoringRule, UserRole, VerificationOutput,
    MAX_SOURCE_CODE_BYTES,
};
pub use verdict::{verdict_for, Verdict, Verdict as SubmissionVerdict};
