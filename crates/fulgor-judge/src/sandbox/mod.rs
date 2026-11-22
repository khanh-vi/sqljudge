//! Sandbox execution dispatch and dialect runners.

pub mod janitor;
pub mod mssql;
pub mod mssql_pool;
pub mod mysql;
pub mod namespace;
pub mod network;
pub mod postgres;
pub mod script;
pub mod sqlite;

pub use janitor::{Janitor, JanitorConfig};
pub use mssql::run_mssql_sandbox_pooled;
pub use mssql_pool::{MssqlPool, MssqlPoolState};
pub use mysql::{run_mysql_sandbox, MySqlSandbox};
pub use namespace::Namespace;
pub use network::{CancelHandle, DatabaseNodeConfig, WireCancellationHandler};
pub use postgres::{run_postgres_sandbox, PgSandbox};
pub use script::{CollectedResult, DatasetScripts, TrustedScript};

use fulgor_ast::VerifiedSql;
use fulgor_core::{
    DatasetSpec, Dialect, FulgorError, ProblemMode, ProblemSpec, VerificationOutput,
};

/// For DML problems: the verification query, with its tables rewritten into the sandbox
/// namespace the dataset was built in. `None` for query-only problems.
pub(crate) fn verification_sql(
    problem: &ProblemSpec,
    dialect: Dialect,
    schema_namespace: &str,
) -> Result<Option<VerifiedSql>, FulgorError> {
    if !matches!(problem.mode, ProblemMode::DmlMutation) {
        return Ok(None);
    }
    let raw = problem.verification_query_for(dialect).ok_or_else(|| {
        FulgorError::ConfigurationError(format!(
            "DML problem missing verification query for {}",
            dialect.as_str()
        ))
    })?;
    fulgor_ast::rewrite_trusted_query(raw, problem, dialect, schema_namespace).map(Some)
}

/// Target configuration for MSSQL execution.
#[derive(Debug, Clone)]
pub struct MssqlEndpoint {
    pub connection_string: String,
    pub pool: Option<MssqlPool>,
}

impl MssqlEndpoint {
    #[must_use]
    pub fn new(connection_string: String) -> Self {
        let pool = MssqlPool::from_connection_string(&connection_string, 5, 2).ok();
        Self {
            connection_string,
            pool,
        }
    }

    #[must_use]
    pub fn with_pool_sizing(connection_string: String, max_size: u32, min_idle: u32) -> Self {
        let pool = MssqlPool::from_connection_string(&connection_string, max_size, min_idle).ok();
        Self {
            connection_string,
            pool,
        }
    }
}

/// Collection of configured database engine sandboxes available for grading.
#[derive(Debug, Clone, Default)]
pub struct SandboxEndpoints {
    pub mssql: Option<MssqlEndpoint>,
    pub pg: Option<PgSandbox>,
    pub mysql: Option<MySqlSandbox>,
}

impl SandboxEndpoints {
    /// Discovers configured endpoints from environment variables without active health probe.
    pub fn from_env() -> Result<Self, FulgorError> {
        let mssql_max = std::env::var("MSSQL_MAX_CONCURRENCY")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(5)
            .clamp(1, 32);
        let mssql_min_idle = std::env::var("MSSQL_POOL_MIN_IDLE")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(2)
            .min(mssql_max);
        let mssql = std::env::var("MSSQL_CONNECTION_STRING")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(|connection_string| {
                MssqlEndpoint::with_pool_sizing(connection_string, mssql_max, mssql_min_idle)
            });

        let pg_concurrency = std::env::var("POSTGRES_MAX_CONCURRENCY")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(4)
            .clamp(1, 32);

        let pg = match std::env::var("POSTGRES_SANDBOX_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
        {
            Some(url) => Some(PgSandbox::from_url(&url, pg_concurrency)?),
            None => None,
        };

        let mysql_concurrency = std::env::var("MYSQL_MAX_CONCURRENCY")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(4)
            .clamp(1, 32);

        let mysql = match std::env::var("MYSQL_SANDBOX_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
        {
            Some(url) => Some(MySqlSandbox::from_url(&url, mysql_concurrency)?),
            None => None,
        };

        Ok(Self { mssql, pg, mysql })
    }
}

/// Executes a verified query against the target database sandbox environment.
///
/// Dispatches directly to the requested engine runner. Missing sandbox configurations
/// return `FulgorError::ConfigurationError` (`SANDBOX_NOT_CONFIGURED`) without falling back.
pub async fn execute_sandbox(
    verified_sql: VerifiedSql,
    problem: ProblemSpec,
    dataset: DatasetSpec,
    endpoints: &SandboxEndpoints,
) -> Result<VerificationOutput, FulgorError> {
    match dataset.dialect {
        Dialect::Sqlite => sqlite::run_sqlite_sandbox(verified_sql, problem, dataset).await,
        Dialect::Mssql => {
            let mssql_endpoint = endpoints.mssql.as_ref().ok_or_else(|| {
                FulgorError::ConfigurationError("SANDBOX_NOT_CONFIGURED: MSSQL".to_string())
            })?;
            if let Some(ref pool) = mssql_endpoint.pool {
                mssql::run_mssql_sandbox_pooled(verified_sql, problem, dataset, pool).await
            } else {
                mssql::run_mssql_sandbox(
                    verified_sql,
                    problem,
                    dataset,
                    &mssql_endpoint.connection_string,
                )
                .await
            }
        }
        Dialect::Postgres => {
            let pg_sandbox = endpoints.pg.as_ref().ok_or_else(|| {
                FulgorError::ConfigurationError("SANDBOX_NOT_CONFIGURED: PostgreSQL".to_string())
            })?;
            let scripts = DatasetScripts::from_dataset(&dataset);
            let ns =
                Namespace::parse(&dataset.schema_namespace).unwrap_or_else(|_| Namespace::new());
            let collected = pg_sandbox
                .collect(&verified_sql, &problem, &dataset, &scripts, &ns)
                .await?;
            Ok(collected.into_verification_output(&problem, &dataset))
        }
        Dialect::Mysql => {
            let mysql_sandbox = endpoints.mysql.as_ref().ok_or_else(|| {
                FulgorError::ConfigurationError("SANDBOX_NOT_CONFIGURED: MySQL".to_string())
            })?;
            let scripts = DatasetScripts::from_dataset(&dataset);
            let ns =
                Namespace::parse(&dataset.schema_namespace).unwrap_or_else(|_| Namespace::new());
            let collected = mysql_sandbox
                .collect(&verified_sql, &problem, &dataset, &scripts, &ns)
                .await?;
            Ok(collected.into_verification_output(&problem, &dataset))
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_endpoint_is_configuration_error() {
        let problem = ProblemSpec {
            allowed_tables: vec!["Users".to_string()],
            ..Default::default()
        };
        let mut dataset = DatasetSpec {
            id: 1,
            problem_id: 1,
            dialect: Dialect::Postgres,
            schema_namespace: "sj_test".into(),
            is_public: true,
            weight_score: 100,
            ddl_script: "".into(),
            seed_script: "".into(),
            expected_columns: Vec::new(),
            expected_row_count: 0,
            expected_hashes: Vec::new(),
            expected_preview: None,
        };

        let (verified_sql, _) = fulgor_ast::verify_and_rewrite(
            "SELECT id FROM Users",
            &problem,
            Dialect::Postgres,
            &dataset.schema_namespace,
        )
        .expect("valid sql");

        let endpoints = SandboxEndpoints::default();
        let res = execute_sandbox(verified_sql, problem, dataset.clone(), &endpoints).await;
        assert!(matches!(res, Err(FulgorError::ConfigurationError(_))));

        dataset.dialect = Dialect::Mysql;
        let problem_mysql = ProblemSpec {
            allowed_tables: vec!["Users".to_string()],
            ..Default::default()
        };
        let (verified_mysql, _) = fulgor_ast::verify_and_rewrite(
            "SELECT id FROM Users",
            &problem_mysql,
            Dialect::Mysql,
            &dataset.schema_namespace,
        )
        .expect("valid sql");
        let res_mysql = execute_sandbox(verified_mysql, problem_mysql, dataset, &endpoints).await;
        assert!(matches!(res_mysql, Err(FulgorError::ConfigurationError(_))));
    }
}
