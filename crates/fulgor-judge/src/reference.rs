//! Reference solution evaluation and golden hash generation.

use crate::sandbox::script::{CollectedResult, DatasetScripts};
use crate::sandbox::{sqlite, Namespace, SandboxEndpoints};
use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, FulgorError, ProblemSpec, ReferenceOutput};
use xxhash_rust::xxh3::xxh3_64;

/// Cache key uniquely identifying a reference solution result set.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RefKey {
    pub problem_id: i64,
    pub dialect: Dialect,
    pub dataset_id: i64,
    pub scripts_hash: u64,
    pub problem_spec: String,
}

impl RefKey {
    #[must_use]
    pub fn new(
        problem: &ProblemSpec,
        dialect: Dialect,
        dataset_id: i64,
        scripts: &DatasetScripts,
    ) -> Self {
        let mut hasher_bytes = Vec::new();
        hasher_bytes.extend_from_slice(scripts.ddl.raw().as_bytes());
        hasher_bytes.extend_from_slice(scripts.seed.raw().as_bytes());
        let scripts_hash = xxh3_64(&hasher_bytes);
        Self {
            problem_id: problem.id,
            dialect,
            dataset_id,
            scripts_hash,
            problem_spec: format!("{problem:?}"),
        }
    }
}

/// Generates authoritative reference output by executing the official reference solution.
pub async fn generate_reference(
    problem: &ProblemSpec,
    dialect: Dialect,
    scripts: &DatasetScripts,
    dataset_id: i64,
    endpoints: &SandboxEndpoints,
) -> Result<ReferenceOutput, FulgorError> {
    let solution_sql = problem.solution_query_for(dialect).ok_or_else(|| {
        FulgorError::ConfigurationError(format!(
            "No reference solution query configured for problem '{}' on dialect {:?}",
            problem.slug, dialect
        ))
    })?;

    let ns = Namespace::new();
    let (verified_sql, _) = verify_and_rewrite(solution_sql, problem, dialect, ns.as_str())?;

    let collected: CollectedResult = match dialect {
        Dialect::Sqlite => {
            let dataset_spec = fulgor_core::DatasetSpec {
                id: dataset_id,
                problem_id: problem.id,
                dialect,
                schema_namespace: ns.as_str().to_string(),
                is_public: true,
                weight_score: 100,
                ddl_script: scripts.ddl.render(&ns, dialect),
                seed_script: scripts.seed.render(&ns, dialect),
                expected_columns: Vec::new(),
                expected_row_count: 0,
                expected_hashes: Vec::new(),
                expected_preview: None,
            };
            sqlite::run_sqlite_sandbox_collected(verified_sql, problem.clone(), dataset_spec)
                .await?
        }
        Dialect::Postgres => {
            let pg_sandbox = endpoints.pg.as_ref().ok_or_else(|| {
                FulgorError::ConfigurationError("SANDBOX_NOT_CONFIGURED: PostgreSQL".to_string())
            })?;
            let dummy_dataset = fulgor_core::DatasetSpec {
                id: dataset_id,
                problem_id: problem.id,
                dialect,
                schema_namespace: ns.as_str().to_string(),
                is_public: true,
                weight_score: 100,
                ddl_script: scripts.ddl.render(&ns, dialect),
                seed_script: scripts.seed.render(&ns, dialect),
                expected_columns: Vec::new(),
                expected_row_count: 0,
                expected_hashes: Vec::new(),
                expected_preview: None,
            };
            pg_sandbox
                .collect(&verified_sql, problem, &dummy_dataset, scripts, &ns)
                .await?
        }
        Dialect::Mysql => {
            let mysql_sandbox = endpoints.mysql.as_ref().ok_or_else(|| {
                FulgorError::ConfigurationError("SANDBOX_NOT_CONFIGURED: MySQL".to_string())
            })?;
            let dummy_dataset = fulgor_core::DatasetSpec {
                id: dataset_id,
                problem_id: problem.id,
                dialect,
                schema_namespace: ns.as_str().to_string(),
                is_public: true,
                weight_score: 100,
                ddl_script: scripts.ddl.render(&ns, dialect),
                seed_script: scripts.seed.render(&ns, dialect),
                expected_columns: Vec::new(),
                expected_row_count: 0,
                expected_hashes: Vec::new(),
                expected_preview: None,
            };
            mysql_sandbox
                .collect(&verified_sql, problem, &dummy_dataset, scripts, &ns)
                .await?
        }
        Dialect::Mssql => {
            let mssql_endpoint = endpoints.mssql.as_ref().ok_or_else(|| {
                FulgorError::ConfigurationError("SANDBOX_NOT_CONFIGURED: MSSQL".to_string())
            })?;
            let dummy_dataset = fulgor_core::DatasetSpec {
                id: dataset_id,
                problem_id: problem.id,
                dialect,
                schema_namespace: ns.as_str().to_string(),
                is_public: true,
                weight_score: 100,
                ddl_script: scripts.ddl.render(&ns, dialect),
                seed_script: scripts.seed.render(&ns, dialect),
                expected_columns: Vec::new(),
                expected_row_count: 0,
                expected_hashes: Vec::new(),
                expected_preview: None,
            };
            if let Some(ref pool) = mssql_endpoint.pool {
                crate::sandbox::mssql::run_mssql_sandbox_collected_pooled(
                    verified_sql,
                    problem.clone(),
                    dummy_dataset,
                    pool,
                )
                .await?
            } else {
                crate::sandbox::mssql::run_mssql_sandbox_collected(
                    verified_sql,
                    problem.clone(),
                    dummy_dataset,
                    &mssql_endpoint.connection_string,
                )
                .await?
            }
        }
    };

    Ok(collected.into_reference_output())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::TrustedScript;

    #[tokio::test]
    async fn test_generate_reference_sqlite() {
        let mut problem = ProblemSpec::default();
        problem.solution_queries.insert(
            "default".to_string(),
            "SELECT id, name FROM Employees ORDER BY id".to_string(),
        );
        problem.allowed_tables = vec!["Employees".to_string()];

        let scripts = DatasetScripts {
            ddl: TrustedScript::new("CREATE TABLE Employees (id INT, name TEXT);"),
            seed: TrustedScript::new("INSERT INTO Employees VALUES (1, 'Alice'), (2, 'Bob');"),
        };

        let endpoints = SandboxEndpoints::default();
        let ref_output = generate_reference(&problem, Dialect::Sqlite, &scripts, 1, &endpoints)
            .await
            .expect("reference solution should execute");

        assert_eq!(ref_output.row_count, 2);
        assert_eq!(ref_output.columns, vec!["id", "name"]);
        assert_eq!(ref_output.hashes.len(), 2);
    }

    #[test]
    fn reference_cache_key_changes_when_problem_changes() {
        let scripts = DatasetScripts {
            ddl: TrustedScript::new("CREATE TABLE Employees (id INT);"),
            seed: TrustedScript::new(""),
        };
        let mut problem = ProblemSpec::default();
        problem
            .solution_queries
            .insert("default".into(), "SELECT id FROM Employees".into());
        let original = RefKey::new(&problem, Dialect::Sqlite, 1, &scripts);
        problem
            .solution_queries
            .insert("default".into(), "SELECT missing FROM Employees".into());
        assert_ne!(
            original,
            RefKey::new(&problem, Dialect::Sqlite, 1, &scripts)
        );
    }
}
