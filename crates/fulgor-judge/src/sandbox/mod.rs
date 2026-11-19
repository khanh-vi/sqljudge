//! Sandbox execution dispatch and dialect runners.

pub mod janitor;
pub mod mssql;
pub mod mysql;
pub mod namespace;
pub mod network;
pub mod postgres;
pub mod script;
pub mod sqlite;

pub use janitor::{Janitor, JanitorConfig};
pub use mysql::{run_mysql_sandbox, MySqlSandbox};
pub use namespace::Namespace;
pub use postgres::{run_postgres_sandbox, PgSandbox};
pub use script::{CollectedResult, DatasetScripts, TrustedScript};

use fulgor_ast::VerifiedSql;
use fulgor_core::{DatasetSpec, Dialect, FulgorError, ProblemSpec, VerificationOutput};
use std::future::Future;
use std::pin::Pin;

/// Abstract execution sandbox interface for multi-dialect grading.
pub trait SandboxExecutor: Send + Sync {
    /// Executes a verified SQL statement against a sandbox environment.
    fn execute(
        &self,
        verified_sql: VerifiedSql,
        problem: ProblemSpec,
        dataset: DatasetSpec,
    ) -> Pin<Box<dyn Future<Output = Result<VerificationOutput, FulgorError>> + Send + '_>>;
}

/// Default sandbox executor dispatching to SQLite in-memory or remote wire workers.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultSandboxExecutor;

impl SandboxExecutor for DefaultSandboxExecutor {
    fn execute(
        &self,
        verified_sql: VerifiedSql,
        problem: ProblemSpec,
        dataset: DatasetSpec,
    ) -> Pin<Box<dyn Future<Output = Result<VerificationOutput, FulgorError>> + Send + '_>> {
        Box::pin(execute_sandbox(verified_sql, problem, dataset))
    }
}

/// Executes a verified query against the target database sandbox environment.
pub async fn execute_sandbox(
    verified_sql: VerifiedSql,
    problem: ProblemSpec,
    dataset: DatasetSpec,
) -> Result<VerificationOutput, FulgorError> {
    match dataset.dialect {
        Dialect::Sqlite => sqlite::run_sqlite_sandbox(verified_sql, problem, dataset).await,
        Dialect::Mssql => Err(FulgorError::ConfigurationError(
            "MSSQL execution requires the explicitly configured Azure SQL sandbox".to_string(),
        )),
        Dialect::Postgres | Dialect::Mysql => {
            sqlite::run_sqlite_sandbox(verified_sql, problem, dataset).await
        }
    }
}
