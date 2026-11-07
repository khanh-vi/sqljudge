#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Integration and unit tests for fulgor-ast.

use fulgor_ast::{sanitize_sql, verify_and_rewrite};
use fulgor_core::{Dialect, ProblemMode, ProblemSpec};

#[test]
fn test_pre_lexer_strips_go() {
    let sql = "SELECT * FROM Employees\nGO\n";
    assert_eq!(sanitize_sql(sql).trim(), "SELECT * FROM Employees");
}

#[test]
fn test_verify_and_rewrite_query_only() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string(), "Departments".to_string()],
        ..Default::default()
    };

    let student_sql =
        "SELECT e.name, d.dept_name FROM Employees e JOIN Departments d ON e.dept_id = d.id";
    let (verified, analysis) =
        verify_and_rewrite(student_sql, &problem, Dialect::Mssql, "ds_p101_hid1").unwrap();

    let rewritten = verified.as_str();
    assert!(
        rewritten.contains("ds_p101_hid1.Employees")
            || rewritten.contains("[ds_p101_hid1].[Employees]")
    );
    assert!(
        rewritten.contains("ds_p101_hid1.Departments")
            || rewritten.contains("[ds_p101_hid1].[Departments]")
    );
    assert_eq!(analysis.referenced_tables.len(), 2);
}

#[test]
fn test_security_violation_multiple_statements() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    let attack_sql = "SELECT * FROM Employees; DROP TABLE Employees;";
    let result = verify_and_rewrite(attack_sql, &problem, Dialect::Mssql, "ds_p101_pub");
    assert!(result.is_err(), "Multiple statements must be rejected");
}

#[test]
fn test_security_violation_banned_procedure() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    let attack_sql = "SELECT * FROM Employees WHERE name = xp_cmdshell('whoami')";
    let result = verify_and_rewrite(attack_sql, &problem, Dialect::Mssql, "ds_p101_pub");
    assert!(result.is_err(), "Banned procedures must be rejected");
}

#[test]
fn test_security_violation_unauthorized_table() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    let unauthorized_sql = "SELECT * FROM AdminUsers";
    let result = verify_and_rewrite(unauthorized_sql, &problem, Dialect::Mssql, "ds_p101_pub");
    assert!(
        result.is_err(),
        "Access to non-whitelisted tables must be rejected"
    );
}

#[test]
fn test_anti_hardcoding_constant_select() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    let hardcoded_sql = "SELECT 1, 'Hardcoded' UNION ALL SELECT 2, 'Answer'";
    let result = verify_and_rewrite(hardcoded_sql, &problem, Dialect::Mssql, "ds_p101_pub");
    assert!(
        result.is_err(),
        "Constant select without table references must be rejected"
    );
}

#[test]
fn test_dml_mutation_rewrite_to_temp_table() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::DmlMutation,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    let update_sql = "UPDATE Employees SET salary = salary * 1.1 WHERE salary < 5000";
    let (verified, _) =
        verify_and_rewrite(update_sql, &problem, Dialect::Mssql, "ds_p101_hid1").unwrap();

    let rewritten = verified.as_str();
    assert!(
        rewritten.contains("#Employees"),
        "MSSQL DML must rewrite to #TempTable"
    );
}
