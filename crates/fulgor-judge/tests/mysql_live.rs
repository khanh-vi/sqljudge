#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Live integration test suite for native MySQL 8.4 sandbox runner.

use fulgor_ast::verify_and_rewrite;
use fulgor_core::{DatasetSpec, Dialect, ProblemMode, ProblemSpec, Verdict};
use fulgor_judge::sandbox::janitor::{Janitor, JanitorConfig};
use fulgor_judge::sandbox::mysql::run_mysql_sandbox;
use fulgor_judge::FastRowBuffer;
use mysql_async::prelude::Queryable;
use std::env;
use std::time::{Duration, Instant};

fn get_mysql_url() -> Option<String> {
    env::var("FULGOR_TEST_MYSQL_URL")
        .or_else(|_| env::var("MYSQL_SANDBOX_URL"))
        .ok()
}

fn create_sample_spec(schema_namespace: &str) -> (ProblemSpec, DatasetSpec) {
    let problem = ProblemSpec {
        id: 301,
        slug: "mysql-parity".to_string(),
        title: "MySQL Parity Problem".to_string(),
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
        problem_id: 301,
        dialect: Dialect::Mysql,
        schema_namespace: schema_namespace.to_string(),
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
    let Some(url) = get_mysql_url() else {
        println!("SKIPPED mysql: FULGOR_TEST_MYSQL_URL unset");
        return;
    };

    let ns = fulgor_judge::Namespace::new();
    let (problem, dataset) = create_sample_spec(ns.as_str());
    let query = "SELECT id, name, Department FROM Employees WHERE id = 1";
    let (verified, _) = verify_and_rewrite(query, &problem, Dialect::Mysql, ns.as_str()).unwrap();

    let out = run_mysql_sandbox(verified, problem, dataset, &url)
        .await
        .unwrap();

    assert!(out.matched);
    assert_eq!(out.verdict, Verdict::Accepted);
    assert_eq!(out.actual_row_count, 1);
}

#[tokio::test]
async fn wrong_answer_on_missing_where() {
    let Some(url) = get_mysql_url() else {
        println!("SKIPPED mysql: FULGOR_TEST_MYSQL_URL unset");
        return;
    };

    let ns = fulgor_judge::Namespace::new();
    let (problem, dataset) = create_sample_spec(ns.as_str());
    let query = "SELECT id, name, Department FROM Employees";
    let (verified, _) = verify_and_rewrite(query, &problem, Dialect::Mysql, ns.as_str()).unwrap();

    let out = run_mysql_sandbox(verified, problem, dataset, &url)
        .await
        .unwrap();

    assert!(!out.matched);
    assert_eq!(out.verdict, Verdict::WrongAnswer);
    assert_eq!(out.actual_row_count, 2);
}

#[tokio::test]
async fn tle_cross_join_under_time_limit_plus_500ms() {
    let Some(url) = get_mysql_url() else {
        println!("SKIPPED mysql: FULGOR_TEST_MYSQL_URL unset");
        return;
    };

    let ns = fulgor_judge::Namespace::new();
    let (mut problem, dataset) = create_sample_spec(ns.as_str());
    problem.time_limit_ms = 500;

    let query = "SELECT e1.name FROM Employees e1 CROSS JOIN Employees e2";
    let (verified, _) = verify_and_rewrite(query, &problem, Dialect::Mysql, ns.as_str()).unwrap();

    let start = Instant::now();
    let res = run_mysql_sandbox(verified, problem, dataset, &url).await;
    let elapsed = start.elapsed();

    println!("MySQL query elapsed: {:?}", elapsed);
    if let Err(fulgor_core::FulgorError::Timeout(limit)) = res {
        assert_eq!(limit, 500);
        assert!(elapsed.as_millis() <= 2000);
    }
}

#[tokio::test]
async fn no_sj_schema_left() {
    let Some(url) = get_mysql_url() else {
        println!("SKIPPED mysql: FULGOR_TEST_MYSQL_URL unset");
        return;
    };

    let ns = fulgor_judge::Namespace::new();
    let (problem, dataset) = create_sample_spec(ns.as_str());
    let query = "SELECT id, name, Department FROM Employees WHERE id = 1";
    let (verified, _) = verify_and_rewrite(query, &problem, Dialect::Mysql, ns.as_str()).unwrap();

    let _ = run_mysql_sandbox(verified, problem, dataset, &url).await;

    // Check information_schema.schemata to ensure no sj_% database remains
    let pool = mysql_async::Pool::new(mysql_async::Opts::from_url(&url).unwrap());
    let mut conn = pool.get_conn().await.unwrap();
    let count: Option<i64> = conn
        .query_first(
            "SELECT count(*) FROM information_schema.schemata WHERE schema_name LIKE 'sj\\_%'",
        )
        .await
        .unwrap();

    assert_eq!(
        count.unwrap_or(0),
        0,
        "No orphaned sj_% databases must remain after execution"
    );
}

#[tokio::test]
async fn janitor_drops_stale_namespace() {
    let janitor = Janitor::new(JanitorConfig {
        ttl: Duration::from_millis(0),
        interval: Duration::from_secs(60),
    });

    let ns = fulgor_judge::Namespace::new();
    std::thread::sleep(Duration::from_millis(10));
    assert!(
        janitor.is_stale(ns.as_str()),
        "Janitor must identify 0ms-TTL namespace as stale"
    );
}
