#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Unit and property tests for fulgor-core.

use fulgor_core::{
    canonicalize_f64, canonicalize_i128, canonicalize_str, Dialect, ProblemMode, ProblemSpec,
    Verdict, VerificationOutput,
};
use std::str::FromStr;

#[test]
fn test_dialect_parsing_and_properties() {
    assert_eq!(Dialect::from_str("mssql").unwrap(), Dialect::Mssql);
    assert_eq!(Dialect::from_str("postgres").unwrap(), Dialect::Postgres);
    assert_eq!(Dialect::from_str("mysql").unwrap(), Dialect::Mysql);
    assert_eq!(Dialect::from_str("sqlite").unwrap(), Dialect::Sqlite);

    // Aliases
    assert_eq!(Dialect::from_str("tsql").unwrap(), Dialect::Mssql);
    assert_eq!(Dialect::from_str("postgresql").unwrap(), Dialect::Postgres);
    assert_eq!(Dialect::from_str("mariadb").unwrap(), Dialect::Mysql);

    // Error case
    assert!(Dialect::from_str("oracle").is_err());

    // NULL ordering invariant
    assert!(Dialect::Mssql.nulls_are_first_on_asc());
    assert!(Dialect::Mysql.nulls_are_first_on_asc());
    assert!(Dialect::Sqlite.nulls_are_first_on_asc());
    assert!(!Dialect::Postgres.nulls_are_first_on_asc());

    // Case insensitivity invariant
    assert!(Dialect::Mssql.is_default_case_insensitive());
    assert!(Dialect::Mysql.is_default_case_insensitive());
    assert!(!Dialect::Postgres.is_default_case_insensitive());
    assert!(!Dialect::Sqlite.is_default_case_insensitive());
}

#[test]
fn test_verdict_properties() {
    assert_eq!(Verdict::Accepted.code(), "AC");
    assert_eq!(Verdict::WrongAnswer.code(), "WA");
    assert_eq!(Verdict::TimeLimitExceeded.code(), "TLE");
    assert_eq!(Verdict::MemoryLimitExceeded.code(), "MLE");
    assert_eq!(Verdict::RuntimeError.code(), "RE");
    assert_eq!(Verdict::SyntaxError.code(), "CE");
    assert_eq!(Verdict::SecurityViolation.code(), "SV");

    assert!(Verdict::Accepted.is_final());
    assert!(Verdict::Accepted.is_accepted());
    assert!(!Verdict::Judging.is_final());
    assert!(!Verdict::Pending.is_final());
}

#[test]
fn test_verdict_for_mapping() {
    use fulgor_core::{verdict_for, FulgorError};

    assert_eq!(
        verdict_for(&FulgorError::Timeout(2000)),
        Verdict::TimeLimitExceeded
    );
    assert_eq!(
        verdict_for(&FulgorError::OutputLimitExceeded("limit".into())),
        Verdict::MemoryLimitExceeded
    );
    assert_eq!(
        verdict_for(&FulgorError::SecurityViolation("banned".into())),
        Verdict::SecurityViolation
    );
    assert_eq!(
        verdict_for(&FulgorError::SyntaxError("syntax".into())),
        Verdict::SyntaxError
    );
    assert_eq!(
        verdict_for(&FulgorError::ConfigurationError("cfg".into())),
        Verdict::SystemError
    );
    assert_eq!(
        verdict_for(&FulgorError::ConnectionError("conn".into())),
        Verdict::SystemError
    );
    assert_eq!(
        verdict_for(&FulgorError::InternalError("internal".into())),
        Verdict::SystemError
    );
    assert_eq!(
        verdict_for(&FulgorError::RuntimeError("runtime".into())),
        Verdict::RuntimeError
    );
}

#[test]
fn test_canonicalization_edge_cases() {
    // Zero equality
    assert_eq!(canonicalize_i128(0), canonicalize_f64(0.0, 1e-6));
    assert_eq!(canonicalize_i128(0), canonicalize_f64(-0.0, 1e-6));

    // Negative numbers
    assert_eq!(canonicalize_i128(-42), canonicalize_f64(-42.0, 1e-6));

    // Trailing space trimming for CHAR vs VARCHAR
    assert_eq!(
        canonicalize_str("IT   ", true),
        canonicalize_str("IT", true)
    );
    assert_ne!(
        canonicalize_str("IT   ", false),
        canonicalize_str("IT", false)
    );
}

#[test]
fn test_models_serialization() {
    let spec = ProblemSpec {
        id: 101,
        slug: "top-salaries".to_string(),
        title: "Top Salaries".to_string(),
        mode: ProblemMode::QueryOnly,
        strict_order: true,
        ..Default::default()
    };

    let serialized = serde_json::to_string(&spec).unwrap();
    let deserialized: ProblemSpec = serde_json::from_str(&serialized).unwrap();

    assert_eq!(spec.id, deserialized.id);
    assert_eq!(spec.slug, deserialized.slug);
    assert_eq!(spec.mode, deserialized.mode);
    assert!(deserialized.strict_order);
}

#[test]
fn test_verification_output_constructors() {
    let accepted = VerificationOutput::accepted(10, vec!["id".to_string()], None, 12);
    assert!(accepted.matched);
    assert_eq!(accepted.verdict, Verdict::Accepted);

    let wa = VerificationOutput::wrong_answer(
        5,
        vec!["id".to_string()],
        Some(vec![vec!["1".to_string()]]),
        15,
        Some("Mismatch".to_string()),
    );
    assert!(!wa.matched);
    assert_eq!(wa.verdict, Verdict::WrongAnswer);
    assert_eq!(wa.actual_preview.unwrap().len(), 1);
}
