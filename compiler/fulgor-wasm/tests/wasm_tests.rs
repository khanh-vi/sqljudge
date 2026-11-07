#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Tests for fulgor-wasm validation functions.

use fulgor_wasm::validate_query_in_browser;

#[test]
fn test_validate_query_valid() {
    let spec_json = r#"{"allowed_tables":["Employees"]}"#;
    let res = validate_query_in_browser("SELECT * FROM Employees", "sqlite", spec_json);
    assert!(res.is_valid());
    assert!(res.error_message().is_none());
}

#[test]
fn test_validate_query_invalid_dialect() {
    let res = validate_query_in_browser("SELECT 1", "unknown_dialect", "{}");
    assert!(!res.is_valid());
    assert!(res.error_message().unwrap().contains("Invalid dialect"));
}

#[test]
fn test_validate_query_syntax_error() {
    let res = validate_query_in_browser("SELECT FROM", "sqlite", "{}");
    assert!(!res.is_valid());
    assert!(res.error_message().is_some());
}
