//! # Fulgor AST
//!
//! Sub-millisecond AST parsing, T-SQL pre-lexing, semantic firewall,
//! and namespace rewriting engine for Fulgor SQL Online Judge.

pub mod firewall;
pub mod pre_lexer;
pub mod rewriter;
pub mod verified_sql;

pub use firewall::{get_parser_dialect, inspect_statement, AnalysisResult};
pub use pre_lexer::sanitize_sql;
pub use rewriter::verify_and_rewrite;
pub use verified_sql::VerifiedSql;
