//! Sandbox execution dispatch and dialect runners.

pub mod network;
pub mod sqlite;

use fulgor_ast::VerifiedSql;
use fulgor_core::{DatasetSpec, Dialect, FulgorError, ProblemSpec, VerificationOutput};

/// Executes a verified query against the target database sandbox environment.
pub async fn execute_sandbox(
    verified_sql: VerifiedSql,
    problem: ProblemSpec,
    dataset: DatasetSpec,
) -> Result<VerificationOutput, FulgorError> {
    match dataset.dialect {
        Dialect::Sqlite => sqlite::run_sqlite_sandbox(verified_sql, problem, dataset).await,
        Dialect::Mssql | Dialect::Postgres | Dialect::Mysql => {
            // For in-process test execution and lightweight environments without live network servers,
            // fall back to isolated in-memory runner.
            sqlite::run_sqlite_sandbox(verified_sql, problem, dataset).await
        }
    }
}
