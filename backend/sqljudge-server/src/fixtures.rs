//! Synthetic datasets used by the internal SQL execution smoke path.

use fulgor_core::{DatasetSpec, Dialect, ProblemMode};

/// The three built-in sample problems (QLGV00–02, Employees / sample GPA tables). They run on SQLite,
/// so smoke and persistence scripts keep using them, but once `problem-bank/` is installed they are
/// left out of the practice list: students only see the T-SQL bank. Opening them by slug, using them
/// in a contest and submitting to them still works.
pub const SAMPLE_PROBLEM_SLUGS: [&str; 3] = [
    "engineering-staff-roster",
    "student-highest-gpa-by-class",
    "high-gpa-students",
];
use fulgor_judge::{FastRowBuffer, Namespace};

pub fn new_sandbox_namespace() -> String {
    Namespace::new().as_str().to_string()
}

pub fn sample_dataset(
    dialect: Dialect,
    problem_id: i64,
    mode: ProblemMode,
    namespace: &str,
) -> DatasetSpec {
    let (ddl_script, seed_script) = match (dialect, mode) {
        (Dialect::Mssql, ProblemMode::QueryOnly | ProblemMode::DmlMutation) => (
            format!(
                "CREATE TABLE [{namespace}].[Employees] (id INT PRIMARY KEY, name NVARCHAR(100), Department NVARCHAR(100));"
            ),
            format!(
                "INSERT INTO [{namespace}].[Employees] VALUES (1, N'Alice', N'Engineering'), (2, N'Bob', N'HR');"
            ),
        ),
        _ => (
            "CREATE TABLE Employees (id INTEGER PRIMARY KEY, name TEXT, Department TEXT);".to_string(),
            "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR');".to_string(),
        ),
    };

    let mut row = FastRowBuffer::new();
    let num = fulgor_core::canonical_numeric_i128(1, 1e-6).unwrap_or(1_000_000);
    row.push_num(num);
    let _ = row.push_text("Alice");
    let _ = row.push_text("Engineering");

    DatasetSpec {
        id: 1,
        problem_id,
        dialect,
        schema_namespace: namespace.to_string(),
        is_public: true,
        weight_score: 100,
        ddl_script,
        seed_script,
        expected_columns: vec![
            "id".to_string(),
            "name".to_string(),
            "Department".to_string(),
        ],
        expected_row_count: 1,
        expected_hashes: vec![row.finish()],
        expected_preview: Some(vec![vec![
            "1".to_string(),
            "Alice".to_string(),
            "Engineering".to_string(),
        ]]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fulgor_ast::verify_and_rewrite;
    use fulgor_core::{ProblemSpec, Verdict};

    #[tokio::test]
    async fn sample_sqlite_fixture_accepts_the_expected_query(
    ) -> Result<(), fulgor_core::FulgorError> {
        let namespace = "sample";
        let problem = ProblemSpec {
            mode: ProblemMode::QueryOnly,
            allowed_tables: vec!["Employees".to_string()],
            ..Default::default()
        };
        let dataset = sample_dataset(Dialect::Sqlite, problem.id, problem.mode, namespace);
        let (verified, _) = verify_and_rewrite(
            "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering'",
            &problem,
            Dialect::Sqlite,
            namespace,
        )?;

        let endpoints = fulgor_judge::SandboxEndpoints::default();
        let output = fulgor_judge::execute_sandbox(verified, problem, dataset, &endpoints).await?;

        assert_eq!(output.verdict, Verdict::Accepted);
        Ok(())
    }
}
