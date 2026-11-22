//! Problem Bank, schema inspection, and dry-run preview endpoints.

use axum::{
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, ProblemMode, ResultSetDiff, VerificationOutput};
use fulgor_judge::execute_sandbox;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;

use crate::auth::{AdminUser, OptionalAuthUser};
use crate::diff_builder::build_result_set_diff;
use crate::errors::source_too_large_error;
use crate::fixtures::{new_sandbox_namespace, sample_dataset};
use crate::models::{ProblemDatasetRecord, ProblemRecord, TagDto};
use crate::security::{extract_trusted_client_ip, RateLimitVerdict};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct RunQueryRequest {
    pub dialect: String,
    pub source_code: String,
}

#[derive(Debug, Serialize)]
pub struct DryRunResponse {
    #[serde(flatten)]
    pub output: VerificationOutput,
    pub diff: Option<ResultSetDiff>,
}

#[derive(Debug, Serialize)]
pub struct ProblemDetailDto {
    pub id: i64,
    pub code: String,
    pub slug: String,
    pub title: String,
    pub environment_slug: String,
    pub difficulty: String,
    pub mode: ProblemMode,
    pub statement_md: String,
    pub hint_md: Option<String>,
    pub editorial_md: Option<String>,
    pub strict_order: bool,
    pub case_sensitive_cols: bool,
    pub allowed_tables: Vec<String>,
    pub forbidden_ast_keywords: Vec<String>,
    pub time_limit_ms: u64,
    pub total_points: i32,
    pub accepted_count: i32,
    pub submission_count: i32,
    pub tags: Vec<TagDto>,
    pub starter_queries: HashMap<String, String>,
    /// Dialects this problem has datasets for; the workspace only offers these.
    pub supported_dialects: Vec<Dialect>,
}

impl ProblemDetailDto {
    fn new(p: &ProblemRecord, supported_dialects: Vec<Dialect>) -> Self {
        Self {
            id: p.id,
            code: p.code.clone(),
            slug: p.slug.clone(),
            title: p.title.clone(),
            environment_slug: p.environment_slug.clone(),
            difficulty: p.difficulty.clone(),
            mode: p.mode,
            statement_md: p.statement_md.clone(),
            hint_md: p.hint_md.clone(),
            editorial_md: p.editorial_md.clone(),
            strict_order: p.strict_order,
            case_sensitive_cols: p.case_sensitive_cols,
            allowed_tables: p.allowed_tables.clone(),
            forbidden_ast_keywords: p.forbidden_ast_keywords.clone(),
            time_limit_ms: p.time_limit_ms,
            total_points: p.total_points,
            accepted_count: p.accepted_count,
            submission_count: p.submission_count,
            tags: p.tags.clone(),
            starter_queries: p.starter_queries.clone(),
            supported_dialects,
        }
    }
}

fn database_error(e: String) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({
            "error_code": "DATABASE_ERROR",
            "message": serde_json::Value::String(e),
        })),
    )
}

const fn dialect_label(dialect: Dialect) -> &'static str {
    match dialect {
        Dialect::Mssql => "SQL Server (T-SQL)",
        Dialect::Postgres => "PostgreSQL",
        Dialect::Mysql => "MySQL",
        Dialect::Sqlite => "SQLite",
    }
}

/// Rejects a dialect the problem has no datasets for; otherwise the judge would silently fall
/// back to the built-in sample table. Problems whose environment has no datasets at all keep the
/// old sample-data behaviour.
pub(crate) async fn ensure_dialect_available(
    state: &AppState,
    problem: &ProblemRecord,
    dialect: Dialect,
) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    let supported = state
        .dialects_for_environment(problem.environment_id)
        .await
        .map_err(database_error)?;
    if supported.is_empty() || supported.contains(&dialect) {
        return Ok(());
    }
    let labels: Vec<&str> = supported.iter().map(|d| dialect_label(*d)).collect();
    Err((
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({
            "error_code": "DIALECT_NOT_AVAILABLE_FOR_PROBLEM",
            "message": format!(
                "Problem {} cannot be solved with {}. Use: {}.",
                problem.code,
                dialect_label(dialect),
                labels.join(", ")
            ),
            "supported_dialects": supported,
        })),
    ))
}

/// GET /api/v1/problems — list problem set.
pub async fn list_problems(
    State(state): State<AppState>,
) -> Result<Json<Vec<ProblemDetailDto>>, (StatusCode, Json<serde_json::Value>)> {
    let mut records = if let Some(ref db) = state.db {
        db.list_problems().await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
    } else {
        let problems = crate::state::read_lock(&state.problems);
        problems.values().cloned().collect()
    };
    records.sort_by_key(|p| p.id);
    let dialects = state
        .dialects_by_environment()
        .await
        .map_err(database_error)?;
    let list: Vec<ProblemDetailDto> = records
        .iter()
        .map(|p| {
            let supported = dialects.get(&p.environment_id).cloned().unwrap_or_default();
            ProblemDetailDto::new(p, supported)
        })
        .collect();
    Ok(Json(list))
}

/// GET /api/v1/problems/:slug — problem statement and constraints.
pub async fn get_problem(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<ProblemDetailDto>, (StatusCode, Json<serde_json::Value>)> {
    let problem = state
        .load_problem_by_slug(&slug)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "PROBLEM_NOT_FOUND",
                    "message": format!("Problem '{slug}' not found.")
                })),
            )
        })?;

    let supported = state
        .dialects_for_environment(problem.environment_id)
        .await
        .map_err(database_error)?;
    Ok(Json(ProblemDetailDto::new(&problem, supported)))
}

/// GET /api/v1/environments/:slug/schema — database schema metadata & sample rows.
pub async fn get_environment_schema(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let env = if let Some(ref db) = state.db {
        db.get_environment_by_slug(&slug).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
    } else {
        let envs = crate::state::read_lock(&state.environments);
        envs.get(&slug).cloned()
    };

    let record = env.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "ENVIRONMENT_NOT_FOUND",
                "message": format!("Environment '{slug}' not found.")
            })),
        )
    })?;

    Ok(Json(record.schema_metadata))
}

async fn resolve_public_dataset(
    state: &AppState,
    problem_record: &ProblemRecord,
    problem_spec: &fulgor_core::ProblemSpec,
    dialect: Dialect,
    runtime_namespace: &str,
) -> (String, fulgor_core::DatasetSpec) {
    if let Ok(datasets) = state
        .load_datasets_for_problem(problem_record.environment_id, dialect)
        .await
    {
        if let Some(ds) = datasets
            .iter()
            .find(|d| d.is_public)
            .or_else(|| datasets.first())
        {
            let spec = state
                .prepare_dataset_spec(problem_spec, ds, runtime_namespace)
                .await;
            return (ds.dataset_name.clone(), spec);
        }
    }

    let sample = sample_dataset(
        dialect,
        problem_spec.id,
        problem_spec.mode,
        runtime_namespace,
    );
    let fallback_rec = ProblemDatasetRecord {
        id: sample.id,
        environment_id: problem_record.environment_id,
        dialect,
        dataset_name: "Public Test #1".to_string(),
        schema_namespace: runtime_namespace.to_string(),
        is_public: true,
        weight_score: 100,
        ddl_script: sample.ddl_script,
        seed_script: sample.seed_script,
    };
    let spec = state
        .prepare_dataset_spec(problem_spec, &fallback_rec, runtime_namespace)
        .await;
    ("Public Test #1".to_string(), spec)
}

/// POST /api/v1/problems/:slug/run — dry-run query against the public dataset.
pub async fn run_query(
    State(state): State<AppState>,
    OptionalAuthUser(viewer): OptionalAuthUser,
    headers: HeaderMap,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    Path(slug): Path<String>,
    Json(payload): Json<RunQueryRequest>,
) -> Result<Json<DryRunResponse>, (StatusCode, Json<serde_json::Value>)> {
    if payload.source_code.len() > crate::routes::submissions::MAX_SOURCE_CODE_BYTES {
        return Err(source_too_large_error());
    }

    let client_ip = extract_trusted_client_ip(&headers, connect_info.map(|c| c.0));
    let actor_key = viewer
        .as_ref()
        .map(|u| format!("user:{}", u.id))
        .or_else(|| client_ip.as_ref().map(|ip| format!("ip:{ip}")));

    if let Some(key) = actor_key {
        match state.rate_limiter.check_dry_run(&key, client_ip.as_deref()) {
            RateLimitVerdict::UserThrottled { retry_after_secs }
            | RateLimitVerdict::SubnetThrottled { retry_after_secs } => {
                return Err((
                    StatusCode::TOO_MANY_REQUESTS,
                    Json(serde_json::json!({
                        "error_code": "DRY_RUN_RATE_LIMIT_EXCEEDED",
                        "message": format!("Dry-run rate limit exceeded. Retry in {retry_after_secs}s."),
                        "retry_after_secs": retry_after_secs,
                    })),
                ));
            }
            RateLimitVerdict::Allowed | RateLimitVerdict::ActiveJudgingInProgress => {}
        }
    }

    let dialect = payload.dialect.parse::<Dialect>().map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "INVALID_DIALECT",
                "message": e.to_string()
            })),
        )
    })?;

    if dialect == Dialect::Mysql {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "DIALECT_NOT_SUPPORTED",
                "message": "MySQL is not enabled on this platform. Please use SQLite, PostgreSQL, or MSSQL."
            })),
        ));
    }

    let mssql_connection = if dialect == Dialect::Mssql {
        if !crate::mssql_judge_enabled() {
            return Err((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({
                    "error_code": "MSSQL_JUDGE_DISABLED",
                    "message": "Azure SQL judging is disabled."
                })),
            ));
        }
        let connection_string = std::env::var("MSSQL_CONNECTION_STRING").map_err(|_| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({
                    "error_code": "MSSQL_SANDBOX_NOT_CONFIGURED",
                    "message": "Azure SQL sandbox connection is not configured."
                })),
            )
        })?;
        Some(connection_string)
    } else {
        None
    };
    let problem_record = state
        .load_problem_by_slug(&slug)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "PROBLEM_NOT_FOUND",
                    "message": format!("Problem '{slug}' not found.")
                })),
            )
        })?;
    ensure_dialect_available(&state, &problem_record, dialect).await?;

    let problem_spec = problem_record.to_problem_spec();
    let namespace = new_sandbox_namespace();
    let (ds_name, dataset) =
        resolve_public_dataset(&state, &problem_record, &problem_spec, dialect, &namespace).await;

    let expected_cols = dataset.expected_columns.clone();
    let expected_preview = dataset.expected_preview.clone().unwrap_or_default();
    let expected_total_rows = dataset.expected_row_count;

    let (verified_sql, _) =
        verify_and_rewrite(&payload.source_code, &problem_spec, dialect, &namespace).map_err(
            |e| {
                (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({
                        "error_code": "AST_VALIDATION_ERROR",
                        "message": e.to_string()
                    })),
                )
            },
        )?;

    let output = if let Some(connection_string) = mssql_connection {
        let _permit = std::sync::Arc::clone(&state.mssql_semaphore)
            .try_acquire_owned()
            .map_err(|_| {
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    Json(serde_json::json!({
                        "error_code": "MSSQL_SANDBOX_BUSY",
                        "message": "An Azure SQL sandbox execution is already in progress."
                    })),
                )
            })?;
        fulgor_judge::sandbox::mssql::run_mssql_sandbox(
            verified_sql,
            problem_spec.clone(),
            dataset,
            &connection_string,
        )
        .await
        .map_err(|e| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({
                    "error_code": "MSSQL_EXECUTION_FAILED",
                    "message": e.to_string()
                })),
            )
        })?
    } else {
        execute_sandbox(
            verified_sql,
            problem_spec.clone(),
            dataset,
            &state.endpoints,
        )
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error_code": "EXECUTION_ERROR",
                    "message": e.to_string()
                })),
            )
        })?
    };

    let diff = Some(build_result_set_diff(
        &ds_name,
        true,
        &problem_spec,
        &expected_cols,
        &expected_preview,
        expected_total_rows,
        &output.actual_columns,
        output.actual_preview.as_deref().unwrap_or(&[]),
        output.actual_row_count,
        output.verdict,
    ));

    Ok(Json(DryRunResponse { output, diff }))
}

/// POST /api/v1/admin/sandboxes/:slug/run — internal Azure SQL dry run.
pub async fn run_mssql_query(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path(slug): Path<String>,
    Json(payload): Json<RunQueryRequest>,
) -> Result<Json<DryRunResponse>, (StatusCode, Json<serde_json::Value>)> {
    if payload.source_code.len() > crate::routes::submissions::MAX_SOURCE_CODE_BYTES {
        return Err(source_too_large_error());
    }

    if !crate::mssql_judge_enabled() {
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "error_code": "MSSQL_JUDGE_DISABLED",
                "message": "Internal Azure SQL judging is disabled."
            })),
        ));
    }

    let connection_string = std::env::var("MSSQL_CONNECTION_STRING").map_err(|_| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "error_code": "MSSQL_SANDBOX_NOT_CONFIGURED",
                "message": "Azure SQL sandbox connection is not configured."
            })),
        )
    })?;

    let dialect = payload.dialect.parse::<Dialect>().map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "INVALID_DIALECT",
                "message": e.to_string()
            })),
        )
    })?;
    if dialect != Dialect::Mssql {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "MSSQL_DIALECT_REQUIRED",
                "message": "This internal sandbox endpoint accepts MSSQL only."
            })),
        ));
    }

    let record = state
        .load_problem_by_slug(&slug)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "PROBLEM_NOT_FOUND",
                    "message": format!("Problem '{slug}' not found.")
                })),
            )
        })?;
    ensure_dialect_available(&state, &record, Dialect::Mssql).await?;

    let problem = record.to_problem_spec();
    let namespace = new_sandbox_namespace();
    let (ds_name, dataset) =
        resolve_public_dataset(&state, &record, &problem, Dialect::Mssql, &namespace).await;

    let expected_cols = dataset.expected_columns.clone();
    let expected_preview = dataset.expected_preview.clone().unwrap_or_default();
    let expected_total_rows = dataset.expected_row_count;

    let (verified_sql, _) =
        verify_and_rewrite(&payload.source_code, &problem, Dialect::Mssql, &namespace).map_err(
            |error| {
                (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({
                        "error_code": "AST_VALIDATION_ERROR",
                        "message": error.to_string()
                    })),
                )
            },
        )?;
    let _permit = std::sync::Arc::clone(&state.mssql_semaphore)
        .try_acquire_owned()
        .map_err(|_| {
            (
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({
                    "error_code": "MSSQL_SANDBOX_BUSY",
                    "message": "An Azure SQL sandbox execution is already in progress."
                })),
            )
        })?;
    let output = fulgor_judge::sandbox::mssql::run_mssql_sandbox(
        verified_sql,
        problem.clone(),
        dataset,
        &connection_string,
    )
    .await
    .map_err(|error| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "error_code": "MSSQL_EXECUTION_FAILED",
                "message": error.to_string()
            })),
        )
    })?;

    let diff = Some(build_result_set_diff(
        &ds_name,
        true,
        &problem,
        &expected_cols,
        &expected_preview,
        expected_total_rows,
        &output.actual_columns,
        output.actual_preview.as_deref().unwrap_or(&[]),
        output.actual_row_count,
        output.verdict,
    ));

    Ok(Json(DryRunResponse { output, diff }))
}
