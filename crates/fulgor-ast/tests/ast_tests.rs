#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Integration and unit tests for fulgor-ast.

use fulgor_ast::{rewrite_trusted_query, sanitize_sql, verify_and_rewrite};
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
fn test_mssql_rewrite_preserves_escaped_national_strings() {
    let problem = ProblemSpec {
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["HOCVIEN".to_string()],
        ..Default::default()
    };
    let sql = "SELECT * FROM HOCVIEN WHERE HO = N'O''Brien' AND HO <> 'D''Angelo'";
    let (verified, _) = verify_and_rewrite(sql, &problem, Dialect::Mssql, "sandbox").unwrap();
    assert!(verified.as_str().contains("N'O''Brien'"));
    assert!(verified.as_str().contains("'D''Angelo'"));
    assert!(verified.as_str().contains("sandbox.HOCVIEN"));

    let trusted = rewrite_trusted_query(sql, &problem, Dialect::Mssql, "sandbox").unwrap();
    assert!(trusted.as_str().contains("N'O''Brien'"));
    assert!(trusted.as_str().contains("'D''Angelo'"));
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
fn test_dml_mutation_rewrites_to_namespace_table() {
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
        rewritten.contains("ds_p101_hid1.Employees"),
        "MSSQL DML must rewrite to schema namespace qualified table"
    );
}

#[test]
fn test_dml_rewrites_to_namespace_table_mssql_pg_mysql() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::DmlMutation,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    let delete_sql = "DELETE FROM Employees WHERE id = 1";
    for dialect in [Dialect::Mssql, Dialect::Postgres, Dialect::Mysql] {
        let (verified, _) =
            verify_and_rewrite(delete_sql, &problem, dialect, "sj_namespace").unwrap();
        assert!(
            verified.as_str().contains("sj_namespace.Employees"),
            "Dialect {:?} DML must target sj_namespace.Employees",
            dialect
        );
    }
}

#[test]
fn test_rewriter_canonicalizes_table_case_from_allowed_tables() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["KHACHHANG".to_string()],
        ..Default::default()
    };

    let sql = "SELECT * FROM khachhang";
    let (verified, _) = verify_and_rewrite(sql, &problem, Dialect::Mysql, "sj_store").unwrap();
    assert!(
        verified.as_str().contains("sj_store.KHACHHANG"),
        "Table casing must be canonicalized from allowed_tables"
    );
}

#[test]
fn test_subquery_firewall_blocks_unauthorized_table_in_where_and_select() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    let attacks = [
        "SELECT * FROM Employees WHERE EXISTS (SELECT 1 FROM pg_roles)",
        "SELECT id, (SELECT COUNT(*) FROM secret) FROM Employees",
        "SELECT * FROM pg_catalog.pg_roles",
    ];
    for attack in attacks {
        assert!(
            verify_and_rewrite(attack, &problem, Dialect::Postgres, "sj_ns").is_err(),
            "Subquery/cross-schema attack must be rejected: {attack}"
        );
    }

    let dml_problem = ProblemSpec {
        id: 2,
        mode: ProblemMode::DmlMutation,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };
    assert!(
        verify_and_rewrite(
            "INSERT INTO Employees SELECT * FROM pg_roles",
            &dml_problem,
            Dialect::Postgres,
            "sj_ns"
        )
        .is_err(),
        "INSERT ... SELECT from unauthorized table must be rejected"
    );
}

#[test]
fn test_firewall_allows_benign_literals_containing_banned_substrings() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string()],
        forbidden_ast_keywords: vec!["LIMIT".to_string()],
        ..Default::default()
    };

    let safe_sql =
        "SELECT name FROM Employees WHERE dept = 'SKILLS' OR note = 'ATTACHMENT SLEEPING LIMIT 5'";
    assert!(
        verify_and_rewrite(safe_sql, &problem, Dialect::Postgres, "sj_ns").is_ok(),
        "Benign string literals must not trigger keyword firewall false positives"
    );
}

#[test]
fn test_rewriter_preserves_cte_names_and_rewrites_subqueries() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    let cte_sql = "WITH TopEmp AS (SELECT id FROM Employees WHERE id IN (SELECT id FROM Employees)) SELECT * FROM TopEmp";
    let (verified, _) = verify_and_rewrite(cte_sql, &problem, Dialect::Postgres, "sj_ns").unwrap();
    let rewritten = verified.as_str();
    assert!(
        rewritten.contains("sj_ns.Employees"),
        "Physical table references inside CTE/subquery must be namespace-qualified: {rewritten}"
    );
    assert!(
        !rewritten.contains("sj_ns.TopEmp"),
        "CTE names must NOT be prefixed with schema namespace: {rewritten}"
    );
}

#[test]
fn test_rewriter_preserves_quoted_reserved_cte_reference() {
    let problem = ProblemSpec {
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };
    let (verified, _) = verify_and_rewrite(
        "WITH [ORDER] AS (SELECT id FROM Employees) SELECT * FROM [ORDER]",
        &problem,
        Dialect::Mssql,
        "sj_ns",
    )
    .unwrap();
    let rewritten = verified.as_str();
    assert!(rewritten.contains("FROM [ORDER]"), "{rewritten}");
    assert!(rewritten.contains("sj_ns.Employees"), "{rewritten}");
    sqlparser::parser::Parser::parse_sql(&sqlparser::dialect::MsSqlDialect {}, rewritten).unwrap();
}

#[test]
fn test_rewrite_trusted_query_qualifies_check_query_of_dml_problem() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::DmlMutation,
        allowed_tables: vec!["SANPHAM".to_string()],
        ..Default::default()
    };

    let rewritten = rewrite_trusted_query(
        "SELECT MASP, GIA FROM SANPHAM",
        &problem,
        Dialect::Mssql,
        "sj_abc",
    )
    .unwrap();
    let sql = rewritten.as_str();
    assert!(
        sql.contains("sj_abc.SANPHAM") || sql.contains("[sj_abc].[SANPHAM]"),
        "{sql}"
    );

    let pg = rewrite_trusted_query(
        "SELECT MASP FROM sanpham",
        &problem,
        Dialect::Postgres,
        "sj_abc",
    )
    .unwrap();
    assert!(pg.as_str().contains("sj_abc."), "{}", pg.as_str());
}

#[test]
fn test_rewrite_trusted_query_requires_single_select() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::DmlMutation,
        allowed_tables: vec!["SANPHAM".to_string()],
        ..Default::default()
    };

    for sql in [
        "UPDATE SANPHAM SET GIA = 0",
        "SELECT MASP FROM SANPHAM; SELECT GIA FROM SANPHAM",
        "",
    ] {
        assert!(
            rewrite_trusted_query(sql, &problem, Dialect::Mssql, "sj_abc").is_err(),
            "must reject: {sql}"
        );
    }
}

fn rewrite_hr(sql: &str, dialect: Dialect) -> Result<String, String> {
    let problem = ProblemSpec {
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string(), "Departments".to_string()],
        ..Default::default()
    };
    verify_and_rewrite(sql, &problem, dialect, "sj_ns")
        .map(|(verified, _)| verified.as_str().to_string())
        .map_err(|e| e.to_string())
}

#[test]
fn test_quantified_comparison_with_subquery() {
    for dialect in [
        Dialect::Mssql,
        Dialect::Postgres,
        Dialect::Mysql,
        Dialect::Sqlite,
    ] {
        for (quantifier, rendered) in [
            (">= ALL", ">= ALL(SELECT"),
            ("> any", "> ANY(SELECT"),
            ("= SOME", "= ANY(SELECT"),
            ("<> ALL /* c */", "<> ALL(SELECT"),
        ] {
            let sql = format!(
                "SELECT id FROM Employees WHERE salary {quantifier} (SELECT salary FROM Employees WHERE (id > 0)) AND id > 1"
            );
            let rewritten = rewrite_hr(&sql, dialect).unwrap();
            assert!(rewritten.contains(rendered), "{dialect:?}: {rewritten}");
            // SQLite has no schema to put in front of the table.
            if dialect != Dialect::Sqlite {
                assert!(!rewritten.contains("FROM Employees"), "{rewritten}");
            }
            assert!(rewritten.ends_with(") AND id > 1"), "{rewritten}");
        }
    }
}

#[test]
fn test_quantified_comparison_nested_in_having() {
    let rewritten = rewrite_hr(
        "SELECT dept_id FROM Employees GROUP BY dept_id HAVING COUNT(*) >= ALL (
             SELECT COUNT(*) FROM Employees
             WHERE name <> N'O''Brien' AND dept_id = ANY ((SELECT id FROM Departments))
             GROUP BY dept_id)",
        Dialect::Mssql,
    )
    .unwrap();
    assert!(rewritten.contains("COUNT(*) >= ALL(SELECT"), "{rewritten}");
    assert!(rewritten.contains("dept_id = ANY(SELECT"), "{rewritten}");
    assert!(rewritten.contains("N'O''Brien'"), "{rewritten}");
    assert!(rewritten.contains("sj_ns.Departments"), "{rewritten}");
    assert_eq!(rewritten.matches("sj_ns.Employees").count(), 2);
}

#[test]
fn test_quantified_subquery_is_still_checked_by_the_firewall() {
    for sql in [
        "SELECT id FROM Employees WHERE id >= ALL (SELECT id FROM Secrets)",
        "SELECT id FROM Employees WHERE id = SOME (SELECT object_id FROM sys.tables)",
        "SELECT id FROM Employees WHERE id > ANY (SELECT id FROM Employees); DROP TABLE Employees",
        "SELECT id FROM Employees WHERE id > ANY (SELECT id FROM Employees",
    ] {
        assert!(
            rewrite_hr(sql, Dialect::Mssql).is_err(),
            "must reject: {sql}"
        );
    }
}

#[test]
fn test_union_all_with_parenthesized_select_is_unchanged() {
    let rewritten = rewrite_hr(
        "SELECT id FROM Employees UNION ALL (SELECT id FROM Departments)",
        Dialect::Mssql,
    )
    .unwrap();
    assert!(rewritten.contains("UNION ALL (SELECT"), "{rewritten}");
}
