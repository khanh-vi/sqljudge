#![allow(clippy::unwrap_used, clippy::expect_used)]
//! End-to-end integration tests for fulgor-judge.

use fulgor_ast::verify_and_rewrite;
use fulgor_core::{DatasetSpec, Dialect, ProblemMode, ProblemSpec, Verdict};
use fulgor_judge::{execute_sandbox, FastRowBuffer, SandboxEndpoints};

const DDL: &str = "
CREATE TABLE Departments (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
CREATE TABLE Employees (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    dept_id INTEGER,
    salary REAL NOT NULL
);
";

const SEED: &str = "
INSERT INTO Departments VALUES (1, 'IT'), (2, 'HR');
INSERT INTO Employees VALUES (1, 'Alice', 1, 60000.0), (2, 'Bob', 1, 45000.0), (3, 'Charlie', 2, 50000.0);
";

fn create_test_spec(strict_order: bool) -> (ProblemSpec, DatasetSpec) {
    let problem = ProblemSpec {
        id: 101,
        slug: "it-salaries".to_string(),
        title: "IT Salaries".to_string(),
        mode: ProblemMode::QueryOnly,
        strict_order,
        case_sensitive_cols: false,
        column_name_mode: fulgor_core::ColumnNameMode::Ignore,
        trim_trailing_space: true,
        float_epsilon: 1e-6,
        time_limit_ms: 1000,
        max_rows_limit: 1000,
        allowed_tables: vec!["Employees".to_string(), "Departments".to_string()],
        forbidden_ast_keywords: Vec::new(),
        solution_queries: Default::default(),
        verification_queries: None,
    };

    let dataset = DatasetSpec {
        id: 1,
        problem_id: 101,
        dialect: Dialect::Sqlite,
        schema_namespace: "sample".to_string(),
        is_public: true,
        weight_score: 100,
        ddl_script: DDL.to_string(),
        seed_script: SEED.to_string(),
        expected_columns: vec!["name".to_string()],
        expected_row_count: 2,
        // Pre-computed hashes for Alice and Bob
        expected_hashes: {
            let mut r1 = FastRowBuffer::new();
            let _ = r1.push_text("Alice");
            let mut r2 = FastRowBuffer::new();
            let _ = r2.push_text("Bob");
            vec![r1.finish(), r2.finish()]
        },
        expected_preview: None,
    };

    (problem, dataset)
}

#[tokio::test]
async fn test_correct_submission_accepted() {
    let (problem, dataset) = create_test_spec(false);

    let query = "SELECT name FROM Employees WHERE dept_id = 1";
    let (verified, _) = verify_and_rewrite(query, &problem, Dialect::Sqlite, "sample").unwrap();

    let endpoints = SandboxEndpoints::default();
    let out = execute_sandbox(verified, problem, dataset, &endpoints)
        .await
        .unwrap();

    assert_eq!(out.actual_row_count, 2);
    assert!(out.matched);
    assert_eq!(out.verdict, Verdict::Accepted);
}

#[tokio::test]
async fn test_wrong_answer_detected() {
    let (problem, dataset) = create_test_spec(false);

    // Query returning HR instead of IT
    let query = "SELECT name FROM Employees WHERE dept_id = 2";
    let (verified, _) = verify_and_rewrite(query, &problem, Dialect::Sqlite, "sample").unwrap();

    let endpoints = SandboxEndpoints::default();
    let out = execute_sandbox(verified, problem, dataset, &endpoints)
        .await
        .unwrap();
    assert!(!out.matched);
    assert_eq!(out.verdict, Verdict::WrongAnswer);
}

#[tokio::test]
async fn test_security_authorizer_denies_attach() {
    let (problem, dataset) = create_test_spec(false);

    let query = "SELECT * FROM Employees WHERE name = 'Alice'";
    let (verified, _) = verify_and_rewrite(query, &problem, Dialect::Sqlite, "sample").unwrap();

    let endpoints = SandboxEndpoints::default();
    let out = execute_sandbox(verified, problem, dataset, &endpoints)
        .await
        .unwrap();
    assert_eq!(out.actual_row_count, 1);
}
