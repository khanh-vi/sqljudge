#![allow(clippy::expect_used)]
use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, ProblemMode, ProblemSpec, Verdict};
use fulgor_judge::sandbox::mssql::run_mssql_sandbox;
use std::env;
use uuid::Uuid;

#[tokio::test]
#[ignore = "requires MSSQL_TEST_CONNECTION_STRING pointing to an isolated Azure SQL sandbox database"]
async fn azure_sql_executes_verified_query_against_isolated_fixture() {
    let connection_string = env::var("MSSQL_TEST_CONNECTION_STRING").expect(
        "MSSQL_TEST_CONNECTION_STRING must point to the disposable Azure SQL sandbox database",
    );
    let namespace = format!("sj_test_{}", Uuid::new_v4().simple());
    let problem = ProblemSpec {
        id: 1,
        slug: "engineering-staff-roster".to_string(),
        title: "Engineering Staff Roster".to_string(),
        mode: ProblemMode::QueryOnly,
        allowed_tables: vec!["Employees".to_string()],
        time_limit_ms: 5_000,
        ..Default::default()
    };
    let dataset = sqljudge_server_fixture(Dialect::Mssql, &namespace);
    let (verified, _) = verify_and_rewrite(
        "SELECT id, name, Department FROM Employees WHERE Department = N'Engineering';",
        &problem,
        Dialect::Mssql,
        &namespace,
    )
    .expect("the sample query must pass the T-SQL AST firewall");

    let output = run_mssql_sandbox(verified, problem, dataset, &connection_string)
        .await
        .expect("Azure SQL must execute the verified sample query");

    assert_eq!(output.verdict, Verdict::Accepted);
}

fn sqljudge_server_fixture(dialect: Dialect, namespace: &str) -> fulgor_core::DatasetSpec {
    let mut row = fulgor_judge::FastRowBuffer::new();
    let num = fulgor_core::canonical_numeric_i128(1, 1e-6).unwrap_or(1_000_000);
    row.push_num(num);
    let _ = row.push_text("Alice");
    let _ = row.push_text("Engineering");

    fulgor_core::DatasetSpec {
        id: 1,
        problem_id: 1,
        dialect,
        schema_namespace: namespace.to_string(),
        is_public: true,
        weight_score: 100,
        ddl_script: format!(
            "CREATE SCHEMA [{namespace}]; CREATE TABLE [{namespace}].[Employees] (id INT PRIMARY KEY, name NVARCHAR(100), Department NVARCHAR(100));"
        ),
        seed_script: format!(
            "INSERT INTO [{namespace}].[Employees] VALUES (1, N'Alice', N'Engineering'), (2, N'Bob', N'HR');"
        ),
        expected_columns: vec!["id".to_string(), "name".to_string(), "Department".to_string()],
        expected_row_count: 1,
        expected_hashes: vec![row.finish()],
        expected_preview: Some(vec![vec![
            "1".to_string(),
            "Alice".to_string(),
            "Engineering".to_string(),
        ]]),
    }
}
