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
    let dialect = payload.dialect.parse::<Dialect>().map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "INVALID_DIALECT",
                "message": e.to_string()
            })),
        )
    })?;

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

    let dataset = fulgor_core::DatasetSpec {
        id: 1,
        problem_id: problem_spec.id,
        dialect,
        schema_namespace: "sample".to_string(),
        is_public: true,
        weight_score: 100,
        ddl_script: "CREATE TABLE Employees (id INTEGER PRIMARY KEY, name TEXT, Department TEXT);"
            .to_string(),
        seed_script: "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR');"
            .to_string(),
        expected_columns: vec![
            "id".to_string(),
            "name".to_string(),
            "Department".to_string(),
        ],
        expected_row_count: 1,
        expected_hashes: vec![],
        expected_preview: Some(vec![vec![
            "1".to_string(),
            "Alice".to_string(),
            "Engineering".to_string(),
        ]]),
    };

    let (verified_sql, _) =
        verify_and_rewrite(&payload.source_code, &problem_spec, dialect, "sample").map_err(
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

    let output = execute_sandbox(verified_sql, problem_spec, dataset)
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
