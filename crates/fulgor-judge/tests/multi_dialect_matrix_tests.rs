#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Comprehensive Multi-Dialect Matrix Test Suite for Fulgor.
//!
//! Validates execution, AST rewriting, firewall security, and canonicalization
//! across all 4 supported database engines:
//!   1. Microsoft SQL Server (T-SQL)
//!   2. PostgreSQL (PL/pgSQL)
//!   3. MySQL 8.4 LTS
//!   4. SQLite 3 (In-Process In-Memory)

use fulgor_ast::{sanitize_sql, verify_and_rewrite};
use fulgor_core::{
    canonicalize_f64, canonicalize_i128, canonicalize_str, DatasetSpec, Dialect, ProblemMode,
    ProblemSpec,
};
use fulgor_judge::sandbox::network::{mysql_scratch_table_name, WireCancellationHandler};
use fulgor_judge::{execute_sandbox, SandboxEndpoints};

// =============================================================================
// 1. MICROSOFT SQL SERVER (T-SQL) TEST MATRIX
// =============================================================================

#[test]
fn test_mssql_pre_lexer_go_token_stripping() {
    let tsql = "
    WITH TopEmployees AS (
        SELECT id, name, salary FROM Employees WHERE dept_id = 1
    )
    SELECT * FROM TopEmployees ORDER BY salary DESC;
    GO
    ";

    let sanitized = sanitize_sql(tsql);
    assert!(
        !sanitized.contains("GO"),
        "GO token must be stripped by pre-lexer"
    );
    assert!(sanitized.contains("WITH TopEmployees AS"));
}

#[test]
fn test_mssql_query_only_ast_namespace_rewriting() {
    let problem = ProblemSpec {
        id: 1,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string(), "Departments".to_string()],
        ..Default::default()
    };

    let query = "SELECT e.name, d.name FROM Employees e JOIN Departments d ON e.dept_id = d.id";
    let (verified, _) =
        verify_and_rewrite(query, &problem, Dialect::Mssql, "ds_mssql_pub").unwrap();

    let sql = verified.as_str();
    assert!(
        sql.contains("ds_mssql_pub.Employees") || sql.contains("[ds_mssql_pub].[Employees]"),
        "MSSQL queries must be prefixed with dataset schema namespace"
    );
}

#[test]
fn test_mssql_dml_mutation_rewrite_to_namespace_table() {
    let problem = ProblemSpec {
        id: 2,
        mode: ProblemMode::DmlMutation,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    let insert_query = "INSERT INTO Employees (id, name, salary) VALUES (10, 'Eve', 85000);";
    let (verified, _) =
        verify_and_rewrite(insert_query, &problem, Dialect::Mssql, "ds_mssql_pub").unwrap();

    assert!(
        verified.as_str().contains("ds_mssql_pub.Employees"),
        "MSSQL DML statements must target schema namespace qualified table"
    );
}

#[test]
fn test_mssql_security_firewall_blocks_xp_cmdshell_and_waitfor() {
    let problem = ProblemSpec {
        id: 3,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    // Attack 1: xp_cmdshell
    let attack_cmdshell = "SELECT * FROM Employees WHERE name = xp_cmdshell('dir')";
    assert!(
        verify_and_rewrite(attack_cmdshell, &problem, Dialect::Mssql, "ds_test").is_err(),
        "xp_cmdshell must be rejected by security firewall"
    );

    // Attack 2: WAITFOR DELAY (Denial of Service)
    let attack_waitfor = "WAITFOR DELAY '00:00:10'; SELECT * FROM Employees;";
    assert!(
        verify_and_rewrite(attack_waitfor, &problem, Dialect::Mssql, "ds_test").is_err(),
        "WAITFOR DELAY must be rejected by security firewall"
    );
}

// =============================================================================
// 2. POSTGRESQL TEST MATRIX
// =============================================================================

#[test]
fn test_postgres_null_ordering_invariant() {
    // In PostgreSQL, NULL sorts LAST on ASC (unlike MSSQL/MySQL/SQLite where it sorts FIRST)
    assert!(
        !Dialect::Postgres.nulls_are_first_on_asc(),
        "PostgreSQL must register NULLs as sorting LAST on ASC"
    );
    assert!(
        Dialect::Mssql.nulls_are_first_on_asc(),
        "MSSQL must register NULLs as sorting FIRST on ASC"
    );
}

#[test]
fn test_postgres_case_sensitivity_invariant() {
    // In PostgreSQL, default string comparison is case-sensitive
    assert!(
        !Dialect::Postgres.is_default_case_insensitive(),
        "PostgreSQL must be case-sensitive by default"
    );
}

#[test]
fn test_postgres_schema_namespace_rewriting() {
    let problem = ProblemSpec {
        id: 201,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["products".to_string()],
        ..Default::default()
    };

    let query = "SELECT id, title, price FROM products WHERE price > 100.0";
    let (verified, _) =
        verify_and_rewrite(query, &problem, Dialect::Postgres, "ds_pg_test").unwrap();

    assert!(
        verified.as_str().contains("ds_pg_test.products"),
        "PostgreSQL table names must be qualified with schema namespace"
    );
}

// =============================================================================
// 3. MYSQL 8.4 LTS TEST MATRIX
// =============================================================================

#[test]
fn test_mysql_scratch_table_prevents_error_1137() {
    // Trap 2 in NOTE.md: MySQL temporary tables fail if self-joined in subqueries.
    // Fulgor assigns physical worker scratch table w03_Employees in sandbox_scratch.
    let table = mysql_scratch_table_name(3, "Employees");
    assert_eq!(table, "sandbox_scratch.w03_Employees");
}

#[test]
fn test_mysql_cancellation_handler() {
    let handler = WireCancellationHandler::new(Dialect::Mysql, 9999);
    assert_eq!(handler.dialect, Dialect::Mysql);
    assert_eq!(handler.connection_id, 9999);
}

// =============================================================================
// 4. SQLITE 3 IN-PROCESS SANDBOX TEST MATRIX
// =============================================================================

const SQLITE_DDL: &str = "
CREATE TABLE Products (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    price REAL NOT NULL
);
";

const SQLITE_SEED: &str = "
INSERT INTO Products VALUES (1, 'Keyboard', 'Hardware', 100.00);
INSERT INTO Products VALUES (2, 'Mouse', 'Hardware', 50.00);
INSERT INTO Products VALUES (3, 'Monitor', 'Hardware', 300.00);
";

#[tokio::test]
async fn test_sqlite_unified_numeric_hashing_parity() {
    // Trap 3 in NOTE.md: SQLite returns integer 100 for ROUND(price, 2) when fractional part is 0,
    // while MSSQL/Postgres return float 100.00.
    // Unified numeric hashing ensures 100 and 100.00 produce identical 16-byte Little-Endian hashes.
    let int_repr = canonicalize_i128(100);
    let float_repr = canonicalize_f64(100.00, 1e-6);
    assert_eq!(
        int_repr, float_repr,
        "SQLite 100 and MSSQL/PG 100.00 must have identical hash bytes"
    );
}

#[tokio::test]
async fn test_sqlite_trailing_space_trimming_parity() {
    // Fixed CHAR(20) padding vs VARCHAR trimming
    let padded = canonicalize_str("Keyboard            ", true);
    let unpadded = canonicalize_str("Keyboard", true);
    assert_eq!(
        padded, unpadded,
        "Trailing whitespace must be trimmed for cross-dialect parity"
    );
}

#[tokio::test]
async fn test_sqlite_in_memory_execution_end_to_end() {
    let problem = ProblemSpec {
        id: 301,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Products".to_string()],
        ..Default::default()
    };

    let dataset = DatasetSpec {
        id: 1,
        problem_id: 301,
        dialect: Dialect::Sqlite,
        schema_namespace: "sample".to_string(),
        is_public: true,
        weight_score: 100,
        ddl_script: SQLITE_DDL.to_string(),
        seed_script: SQLITE_SEED.to_string(),
        expected_columns: vec!["name".to_string(), "price".to_string()],
        expected_row_count: 2,
        expected_hashes: vec![],
        expected_preview: None,
    };

    let query = "SELECT name, price FROM Products WHERE price <= 100.00 ORDER BY price ASC";
    let (verified, _) = verify_and_rewrite(query, &problem, Dialect::Sqlite, "sample").unwrap();

    let output = execute_sandbox(verified, problem, dataset, &SandboxEndpoints::default())
        .await
        .unwrap();

    // Verify 2 products matched: Mouse (50.0) and Keyboard (100.0)
    assert_eq!(output.actual_row_count, 2);
    assert_eq!(output.actual_columns, vec!["name", "price"]);
    let preview = output.actual_preview.unwrap();
    assert_eq!(preview[0][0], "Mouse");
    assert_eq!(preview[1][0], "Keyboard");
}

#[tokio::test]
async fn test_sqlite_timeout_cancellation_intercepts_infinite_loop() {
    // Problem with tight 200ms timeout
    let problem = ProblemSpec {
        id: 302,
        time_limit_ms: 200,
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Products".to_string()],
        ..Default::default()
    };

    let dataset = DatasetSpec {
        id: 2,
        problem_id: 302,
        dialect: Dialect::Sqlite,
        schema_namespace: "sample".to_string(),
        is_public: false,
        weight_score: 100,
        ddl_script: SQLITE_DDL.to_string(),
        seed_script: SQLITE_SEED.to_string(),
        expected_columns: vec!["id".to_string()],
        expected_row_count: 1,
        expected_hashes: vec![],
        expected_preview: None,
    };

    // Deep recursive CTE query that exceeds 200ms
    let runaway_query = "
    WITH RECURSIVE cnt(x) AS (
        SELECT 1 FROM Products
        UNION ALL
        SELECT x + 1 FROM cnt WHERE x < 10000000
    )
    SELECT x FROM cnt;
    ";

    let (verified, _) =
        verify_and_rewrite(runaway_query, &problem, Dialect::Sqlite, "sample").unwrap();

    let result = execute_sandbox(verified, problem, dataset, &SandboxEndpoints::default()).await;
    assert!(
        result.is_err(),
        "Runaway query must be terminated by progress_handler timeout"
    );
}

#[tokio::test]
async fn test_sqlite_ignore_mode_accepts_aliases() {
    let problem = ProblemSpec {
        id: 303,
        mode: ProblemMode::QueryOnly,
        column_name_mode: fulgor_core::ColumnNameMode::Ignore,
        allowed_tables: vec!["Products".to_string()],
        ..Default::default()
    };

    // Calculate expected hashes using baseline query
    let baseline_query =
        "SELECT name, price FROM Products WHERE price <= 100.00 ORDER BY price ASC";
    let (verified_baseline, _) =
        verify_and_rewrite(baseline_query, &problem, Dialect::Sqlite, "sample").unwrap();
    let baseline_dataset = DatasetSpec {
        id: 3,
        problem_id: 303,
        dialect: Dialect::Sqlite,
        schema_namespace: "sample".to_string(),
        is_public: true,
        weight_score: 100,
        ddl_script: SQLITE_DDL.to_string(),
        seed_script: SQLITE_SEED.to_string(),
        expected_columns: vec![],
        expected_row_count: 0,
        expected_hashes: vec![],
        expected_preview: None,
    };
    let baseline_out = fulgor_judge::sandbox::sqlite::run_sqlite_sandbox_collected(
        verified_baseline,
        problem.clone(),
        baseline_dataset,
    )
    .await
    .unwrap();

    let student_query = "SELECT name AS product_name, price * 1.0 AS unit_price FROM Products WHERE price <= 100.00 ORDER BY price ASC";
    let (verified_student, _) =
        verify_and_rewrite(student_query, &problem, Dialect::Sqlite, "sample").unwrap();

    let dataset = DatasetSpec {
        id: 3,
        problem_id: 303,
        dialect: Dialect::Sqlite,
        schema_namespace: "sample".to_string(),
        is_public: true,
        weight_score: 100,
        ddl_script: SQLITE_DDL.to_string(),
        seed_script: SQLITE_SEED.to_string(),
        expected_columns: vec!["name".to_string(), "price".to_string()],
        expected_row_count: 2,
        expected_hashes: baseline_out.hashes,
        expected_preview: baseline_out.preview,
    };

    let output = execute_sandbox(
        verified_student,
        problem,
        dataset,
        &SandboxEndpoints::default(),
    )
    .await
    .unwrap();

    assert_eq!(
        output.verdict,
        fulgor_core::Verdict::Accepted,
        "ColumnNameMode::Ignore must accept column aliases if hashes match"
    );
}

#[test]
fn test_cross_dialect_golden_hash_cell_parity() {
    use fulgor_judge::diff::RowHasher;

    // Row 1: int 42 vs float 42.0 vs string representation
    let mut h1 = RowHasher::new();
    h1.feed_integer(42);
    h1.feed_str("HOCVIEN            ", true);
    let hash1 = h1.finish();

    let mut h2 = RowHasher::new();
    h2.feed_integer(42);
    h2.feed_str("HOCVIEN", true);
    let hash2 = h2.finish();

    assert_eq!(
        hash1, hash2,
        "Trailing whitespace trimming must guarantee cross-dialect hash parity"
    );
}

#[tokio::test]
async fn test_live_multi_dialect_parity_and_isolation() {
    use fulgor_judge::sandbox::{MssqlEndpoint, MySqlSandbox, PgSandbox};
    use fulgor_judge::{generate_reference, DatasetScripts};
    use std::collections::HashMap;

    let mut solutions = HashMap::new();
    solutions.insert(
        "default".to_string(),
        "SELECT id, code, salary FROM Employees ORDER BY id ASC".to_string(),
    );

    let problem = ProblemSpec {
        id: 901,
        slug: "multi-dialect-parity".to_string(),
        title: "Multi Dialect Hash Parity".to_string(),
        mode: ProblemMode::QueryOnly,
        strict_order: true,
        case_sensitive_cols: false,
        column_name_mode: fulgor_core::ColumnNameMode::Ignore,
        trim_trailing_space: true,
        float_epsilon: 1e-6,
        time_limit_ms: 3000,
        max_rows_limit: 1000,
        allowed_tables: vec!["Employees".to_string()],
        forbidden_ast_keywords: Vec::new(),
        solution_queries: solutions,
        verification_queries: None,
    };

    let endpoints = SandboxEndpoints::default();
    let sqlite_scripts = DatasetScripts::new(
        "CREATE TABLE Employees (id INTEGER PRIMARY KEY, code TEXT, salary REAL);",
        "INSERT INTO Employees VALUES (1, '001', 50000.00), (2, '22520001', 62500.50);",
    );
    let sqlite_ref = generate_reference(&problem, Dialect::Sqlite, &sqlite_scripts, 1, &endpoints)
        .await
        .expect("SQLite reference generation should succeed");
    assert_eq!(sqlite_ref.row_count, 2);

    let mut sqlite_hashes = sqlite_ref.hashes.clone();
    sqlite_hashes.sort_unstable();

    // Optional live PostgreSQL parity check
    if let Ok(pg_url) = std::env::var("FULGOR_TEST_POSTGRES_URL") {
        let pg = PgSandbox::from_url(&pg_url, 2).expect("valid PG URL");
        let pg_endpoints = SandboxEndpoints {
            pg: Some(pg),
            ..Default::default()
        };
        let pg_scripts = DatasetScripts::new(
            "CREATE TABLE Employees (id INT PRIMARY KEY, code VARCHAR(20), salary NUMERIC(12,2));",
            "INSERT INTO Employees VALUES (1, '001', 50000.00), (2, '22520001', 62500.50);",
        );
        let pg_ref = generate_reference(&problem, Dialect::Postgres, &pg_scripts, 1, &pg_endpoints)
            .await
            .expect("PostgreSQL parity execution should succeed");
        let mut pg_hashes = pg_ref.hashes;
        pg_hashes.sort_unstable();
        assert_eq!(
            pg_hashes, sqlite_hashes,
            "Postgres hashes must match SQLite"
        );
    } else {
        println!("SKIPPED postgres: FULGOR_TEST_POSTGRES_URL unset");
    }

    // Optional live MySQL parity check
    if let Ok(mysql_url) = std::env::var("FULGOR_TEST_MYSQL_URL") {
        let mysql = MySqlSandbox::from_url(&mysql_url, 2).expect("valid MySQL URL");
        let mysql_endpoints = SandboxEndpoints {
            mysql: Some(mysql),
            ..Default::default()
        };
        let mysql_scripts = DatasetScripts::new(
            "CREATE TABLE Employees (id INT PRIMARY KEY, code VARCHAR(20), salary DECIMAL(12,2));",
            "INSERT INTO Employees VALUES (1, '001', 50000.00), (2, '22520001', 62500.50);",
        );
        let mysql_ref = generate_reference(
            &problem,
            Dialect::Mysql,
            &mysql_scripts,
            1,
            &mysql_endpoints,
        )
        .await
        .expect("MySQL parity execution should succeed");
        let mut mysql_hashes = mysql_ref.hashes;
        mysql_hashes.sort_unstable();
        assert_eq!(
            mysql_hashes, sqlite_hashes,
            "MySQL hashes must match SQLite"
        );
    } else {
        println!("SKIPPED mysql: FULGOR_TEST_MYSQL_URL unset");
    }

    // Optional live MSSQL parity check
    if let Ok(mssql_url) = std::env::var("FULGOR_TEST_MSSQL_URL") {
        let mssql_endpoints = SandboxEndpoints {
            mssql: Some(MssqlEndpoint::new(mssql_url)),
            ..Default::default()
        };
        let mssql_scripts = DatasetScripts::new(
            "CREATE TABLE [{namespace}].[Employees] (id INT PRIMARY KEY, code NVARCHAR(20), salary DECIMAL(12,2));",
            "INSERT INTO [{namespace}].[Employees] VALUES (1, N'001', 50000.00), (2, N'22520001', 62500.50);",
        );
        let mssql_ref = generate_reference(
            &problem,
            Dialect::Mssql,
            &mssql_scripts,
            1,
            &mssql_endpoints,
        )
        .await
        .expect("MSSQL parity execution should succeed");
        let mut mssql_hashes = mssql_ref.hashes;
        mssql_hashes.sort_unstable();
        assert_eq!(
            mssql_hashes, sqlite_hashes,
            "MSSQL hashes must match SQLite"
        );
    } else {
        println!("SKIPPED mssql: FULGOR_TEST_MSSQL_URL unset");
    }
}
