//! # Fulgor Core
//!
//! Shared domain primitives, configuration models, verdicts, and zero-allocation
//! canonicalization utilities for the Fulgor SQL Online Judge engine.

pub mod canonical;
pub mod dialect;
pub mod error;
pub mod models;
pub mod verdict;

pub use canonical::{canonicalize_f64, canonicalize_i128, canonicalize_str, normalize_iso_date};
pub use dialect::{Dialect, Dialect as SqlDialect};
pub use error::FulgorError;
pub use models::{
    CellMismatch, DatasetSpec, DiffStatus, DiffSummary, DiffTableData, ProblemMode, ProblemSpec,
    ResultSetDiff, ScoringRule, UserRole, VerificationOutput,
};
pub use verdict::{Verdict, Verdict as SubmissionVerdict};
