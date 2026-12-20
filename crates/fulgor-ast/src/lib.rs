//! # Fulgor AST
//!
//! Sub-millisecond AST parsing, T-SQL pre-lexing, semantic firewall,
//! and namespace rewriting engine for Fulgor SQL Online Judge.

pub mod firewall;
mod parse;
pub mod pre_lexer;
pub mod rewriter;
pub mod similarity;
pub mod verified_sql;

pub use firewall::{
    compute_ast_fingerprint, compute_ast_fingerprint_from_stmt, get_parser_dialect,
    inspect_statement, AnalysisResult,
};
pub use pre_lexer::sanitize_sql;
pub use rewriter::{rewrite_trusted_query, verify_and_rewrite};
pub use similarity::{
    normalize_for_similarity, shingle_similarity, similarity_key, sql_shape, SimilarityKey,
    SqlShape,
};
pub use verified_sql::VerifiedSql;
