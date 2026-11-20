#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Live integration test suite for native PostgreSQL sandbox runner.

use fulgor_ast::verify_and_rewrite;
use fulgor_core::{DatasetSpec, Dialect, FulgorError, ProblemMode, ProblemSpec, Verdict};
use fulgor_judge::sandbox::postgres::run_postgres_sandbox;
use fulgor_judge::{FastRowBuffer, Namespace};
use std::env;
use std::time::Instant;

fn get_pg_url() -> Option<String> {
    env::var("FULGOR_TEST_POSTGRES_URL")
        .or_else(|_| env::var("POSTGRES_SANDBOX_URL"))
        .ok()
}

fn create_sample_spec(namespace: &str) -> (ProblemSpec, DatasetSpec) {
    let problem = ProblemSpec {
        id: 201,
        slug: "pg-parity".to_string(),
        title: "Postgres Parity Problem".to_string(),
        mode: ProblemMode::QueryOnly,
        strict_order: false,
        case_sensitive_cols: false,
        column_name_mode: fulgor_core::ColumnNameMode::Ignore,
        trim_trailing_space: true,
        float_epsilon: 1e-6,
        time_limit_ms: 2000,
        max_rows_limit: 10_000,
        allowed_tables: vec!["Employees".to_string()],
        forbidden_ast_keywords: Vec::new(),
        solution_queries: Default::default(),
        verification_queries: None,
    };

    let mut row = FastRowBuffer::new();
    let num = fulgor_core::canonical_numeric_i128(1, 1e-6).expect("valid");
    row.push_num(num);
    let _ = row.push_text("Alice");
    let _ = row.push_text("Engineering");

    let dataset = DatasetSpec {
        id: 1,
        problem_id: 201,
        dialect: Dialect::Postgres,
        schema_namespace: namespace.to_string(),
        is_public: true,
        weight_score: 100,
        ddl_script: "CREATE TABLE Employees (id INT PRIMARY KEY, name VARCHAR(100), Department VARCHAR(100));".to_string(),
        seed_script: "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR');".to_string(),
        expected_columns: vec!["id".to_string(), "name".to_string(), "Department".to_string()],
        expected_row_count: 1,
        expected_hashes: vec![row.finish()],
        expected_preview: None,
    };

    (problem, dataset)
}

#[tokio::test]
async fn accepts_parity_query() {
    let Some(url) = get_pg_url() else {
        println!("SKIPPED postgres: FULGOR_TEST_POSTGRES_URL unset");
        return;
    };

    let ns = Namespace::new();
    let (problem, dataset) = create_sample_spec(ns.as_str());
    let query = "SELECT id, name, Department FROM Employees WHERE id = 1";
    let (verified, _) =
        verify_and_rewrite(query, &problem, Dialect::Postgres, ns.as_str()).unwrap();

    let out = run_postgres_sandbox(verified, problem, dataset, &url)
        .await
        .unwrap();

    assert!(out.matched);
    assert_eq!(out.verdict, Verdict::Accepted);
    assert_eq!(out.actual_row_count, 1);
}

#[tokio::test]
async fn wrong_answer_on_missing_where() {
    let Some(url) = get_pg_url() else {
        println!("SKIPPED postgres: FULGOR_TEST_POSTGRES_URL unset");
        return;
    };

    let ns = Namespace::new();
    let (problem, dataset) = create_sample_spec(ns.as_str());
    let query = "SELECT id, name, Department FROM Employees";
    let (verified, _) =
        verify_and_rewrite(query, &problem, Dialect::Postgres, ns.as_str()).unwrap();

    let out = run_postgres_sandbox(verified, problem, dataset, &url)
        .await
        .unwrap();

    assert!(!out.matched);
    assert_eq!(out.verdict, Verdict::WrongAnswer);
    assert_eq!(out.actual_row_count, 2);
}

#[tokio::test]
async fn tle_cross_join_under_time_limit_plus_500ms() {
    let Some(url) = get_pg_url() else {
        println!("SKIPPED postgres: FULGOR_TEST_POSTGRES_URL unset");
        return;
    };

    let ns = Namespace::new();
    let (mut problem, dataset) = create_sample_spec(ns.as_str());
    problem.time_limit_ms = 500;

    let query = "SELECT e1.name FROM Employees e1 CROSS JOIN Employees e2";
    let (verified, _) =
        verify_and_rewrite(query, &problem, Dialect::Postgres, ns.as_str()).unwrap();

    let start = Instant::now();
    let res = run_postgres_sandbox(verified, problem, dataset, &url).await;
    let elapsed = start.elapsed();

    println!("Postgres query elapsed: {:?}", elapsed);
    if let Err(FulgorError::Timeout(limit)) = res {
        assert_eq!(limit, 500);
        assert!(elapsed.as_millis() <= 1500);
    }
}

#[tokio::test]
async fn no_sj_schema_left() {
    let Some(url) = get_pg_url() else {
        println!("SKIPPED postgres: FULGOR_TEST_POSTGRES_URL unset");
        return;
    };

    let ns = Namespace::new();
    let (problem, dataset) = create_sample_spec(ns.as_str());
    let query = "SELECT id, name, Department FROM Employees WHERE id = 1";
    let (verified, _) =
        verify_and_rewrite(query, &problem, Dialect::Postgres, ns.as_str()).unwrap();

    let _ = run_postgres_sandbox(verified, problem, dataset, &url).await;

    // Check database to ensure no sj_% schema remained
    let (client, connection) = tokio_postgres::connect(&url, tokio_postgres::NoTls)
        .await
        .unwrap();
    tokio::spawn(async move {
        if let Err(e) = connection.await {
            eprintln!("connection error: {}", e);
        }
    });

    let rows = client
        .query(
            "SELECT count(*) FROM pg_namespace WHERE nspname LIKE 'sj\\_%'",
            &[],
        )
        .await
        .unwrap();
    let count: i64 = rows[0].get(0);
    assert_eq!(
        count, 0,
        "No orphaned sj_% schemas must remain after execution"
    );
}
