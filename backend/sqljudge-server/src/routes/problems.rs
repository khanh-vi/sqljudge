//! Problem Bank and dry-run preview endpoints.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, ProblemSpec, VerificationOutput};
use fulgor_judge::execute_sandbox;
use serde::{Deserialize, Serialize};

use crate::auth::AdminUser;
use crate::fixtures::{new_sandbox_namespace, sample_dataset};
use crate::models::ProblemRecord;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct RunQueryRequest {
    pub dialect: String,
    pub source_code: String,
}

#[derive(Debug, Serialize)]
pub struct ProblemDetailDto {
    pub id: i64,
    pub code: String,
    pub slug: String,
    pub title: String,
    pub difficulty: String,
    pub statement_md: String,
    pub allowed_tables: Vec<String>,
    pub time_limit_ms: u64,
    pub total_points: i32,
    pub accepted_count: i32,
    pub submission_count: i32,
    pub starter_queries: std::collections::HashMap<String, String>,
}

impl From<&ProblemRecord> for ProblemDetailDto {
    fn from(p: &ProblemRecord) -> Self {
        Self {
            id: p.id,
            code: p.code.clone(),
            slug: p.slug.clone(),
            title: p.title.clone(),
            difficulty: p.difficulty.clone(),
            statement_md: p.statement_md.clone(),
            allowed_tables: p.allowed_tables.clone(),
            time_limit_ms: p.time_limit_ms,
            total_points: p.total_points,
            accepted_count: p.accepted_count,
            submission_count: p.submission_count,
            starter_queries: p.starter_queries.clone(),
        }
    }
}

/// GET /api/v1/problems — list problem set.
pub async fn list_problems(State(state): State<AppState>) -> Json<Vec<ProblemDetailDto>> {
    let problems = crate::state::read_lock(&state.problems);
    let list: Vec<ProblemDetailDto> = problems.values().map(ProblemDetailDto::from).collect();
    Json(list)
}

/// GET /api/v1/problems/:slug — problem statement and constraints.
pub async fn get_problem(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<ProblemDetailDto>, (StatusCode, Json<serde_json::Value>)> {
    let problems = crate::state::read_lock(&state.problems);
    let problem = problems.get(&slug).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "PROBLEM_NOT_FOUND",
                "message": format!("Problem '{slug}' not found.")
            })),
        )
    })?;

    Ok(Json(ProblemDetailDto::from(problem)))
}

/// POST /api/v1/problems/:slug/run — dry-run query against the public dataset.
pub async fn run_query(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Json(payload): Json<RunQueryRequest>,
) -> Result<Json<VerificationOutput>, (StatusCode, Json<serde_json::Value>)> {
    if payload.source_code.len() > crate::routes::submissions::MAX_SOURCE_CODE_BYTES {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "SOURCE_TOO_LARGE",
                "message": format!(
                    "Source code exceeds maximum size limit of {} bytes ({} KiB).",
                    crate::routes::submissions::MAX_SOURCE_CODE_BYTES,
                    crate::routes::submissions::MAX_SOURCE_CODE_BYTES / 1024
                ),
            })),
        ));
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

    if dialect == Dialect::Mssql {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error_code": "MSSQL_INTERNAL_ADMIN_ONLY",
                "message": "Use the administrator sandbox route for internal T-SQL testing."
            })),
        ));
    }

    let problem_record = {
        let problems = crate::state::read_lock(&state.problems);
        problems.get(&slug).cloned().ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "PROBLEM_NOT_FOUND",
                    "message": format!("Problem '{slug}' not found.")
                })),
            )
        })?
    };

    let problem_spec = ProblemSpec {
        id: problem_record.id,
        slug: problem_record.slug,
        title: problem_record.title,
        mode: problem_record.mode,
        allowed_tables: problem_record.allowed_tables,
        time_limit_ms: problem_record.time_limit_ms,
        ..Default::default()
    };

    let namespace = crate::fixtures::new_sandbox_namespace();
    let dataset =
        crate::fixtures::sample_dataset(dialect, problem_spec.id, problem_spec.mode, &namespace);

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

    let output = execute_sandbox(verified_sql, problem_spec, dataset, &state.endpoints)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error_code": "EXECUTION_ERROR",
                    "message": e.to_string()
                })),
            )
        })?;

    Ok(Json(output))
}
/// POST /api/v1/admin/sandboxes/:slug/run — internal Azure SQL dry run.
pub async fn run_mssql_query(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path(slug): Path<String>,
    Json(payload): Json<RunQueryRequest>,
) -> Result<Json<VerificationOutput>, (StatusCode, Json<serde_json::Value>)> {
    if payload.source_code.len() > crate::routes::submissions::MAX_SOURCE_CODE_BYTES {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "SOURCE_TOO_LARGE",
                "message": format!(
                    "Source code exceeds maximum size limit of {} bytes ({} KiB).",
                    crate::routes::submissions::MAX_SOURCE_CODE_BYTES,
                    crate::routes::submissions::MAX_SOURCE_CODE_BYTES / 1024
                ),
            })),
        ));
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

    let record = {
        let problems = crate::state::read_lock(&state.problems);
        problems.get(&slug).cloned().ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "PROBLEM_NOT_FOUND",
                    "message": format!("Problem '{slug}' not found.")
                })),
            )
        })?
    };
    let problem = ProblemSpec {
        id: record.id,
        slug: record.slug,
        title: record.title,
        mode: record.mode,
        allowed_tables: record.allowed_tables,
        forbidden_ast_keywords: record.forbidden_ast_keywords,
        time_limit_ms: record.time_limit_ms,
        ..Default::default()
    };
    let namespace = new_sandbox_namespace();
    let dataset = sample_dataset(Dialect::Mssql, problem.id, problem.mode, &namespace);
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
        problem,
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

    Ok(Json(output))
}
