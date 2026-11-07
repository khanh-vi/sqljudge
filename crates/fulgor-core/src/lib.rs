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
pub use dialect::Dialect;
pub use error::FulgorError;
pub use models::{DatasetSpec, ProblemMode, ProblemSpec, ScoringRule, VerificationOutput};
pub use verdict::Verdict;
