//! Problem Bank, schema inspection, and dry-run preview endpoints.

use axum::{
    extract::{ConnectInfo, Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, ProblemMode, ResultSetDiff, UserRole, Verdict, VerificationOutput};
use fulgor_judge::execute_sandbox;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::time::Instant;

use crate::auth::{AdminUser, AuthUser, OptionalAuthUser};
use crate::diff_builder::build_result_set_diff;
use crate::errors::source_too_large_error;
use crate::fixtures::{new_sandbox_namespace, sample_dataset};
use crate::models::{ProblemDatasetRecord, ProblemRecord, TagDto};
use crate::sandbox_gate::{GateRejection, SandboxKind};
use crate::security::{extract_trusted_client_ip, RateLimitVerdict};
use crate::state::AppState;

fn json_err(status: StatusCode, body: serde_json::Value) -> Response {
    (status, Json(body)).into_response()
}

fn gate_rejection_response(rej: GateRejection) -> Response {
    match rej {
        GateRejection::QueueFull {
            queue_depth,
            retry_after_secs,
        } => {
            let mut res = (
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({
                    "error_code": "SANDBOX_QUEUE_FULL",
                    "message": format!("Sandbox queue is full ({queue_depth} waiting). Retry in {retry_after_secs}s."),
                    "queue_depth": queue_depth,
                    "retry_after_secs": retry_after_secs,
                })),
            )
                .into_response();
            if let Ok(val) = HeaderValue::from_str(&retry_after_secs.to_string()) {
                res.headers_mut().insert(header::RETRY_AFTER, val);
            }
            res
        }
        GateRejection::WaitTimeout {
            waited_ms,
            retry_after_secs,
        } => {
            let mut res = (
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({
                    "error_code": "SANDBOX_WAIT_TIMEOUT",
                    "message": format!("Timed out waiting for a sandbox slot after {waited_ms}ms. Retry in {retry_after_secs}s."),
                    "waited_ms": waited_ms,
                    "retry_after_secs": retry_after_secs,
                })),
            )
                .into_response();
            if let Ok(val) = HeaderValue::from_str(&retry_after_secs.to_string()) {
                res.headers_mut().insert(header::RETRY_AFTER, val);
            }
            res
        }
        GateRejection::Closed => json_err(
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::json!({
                "error_code": "MSSQL_EXECUTION_FAILED",
                "message": "Sandbox gate is unavailable."
            }),
        ),
    }
}

#[derive(Debug, Deserialize)]
pub struct RunQueryRequest {
    pub dialect: String,
    pub source_code: String,
    /// Set when the query is run from inside a contest: if that contest hides verdicts, the
    /// answer carries the query's own result only, no verdict or diff (#105).
    #[serde(default)]
    pub contest_id: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct DryRunResponse {
    #[serde(flatten)]
    pub output: VerificationOutput,
    pub diff: Option<ResultSetDiff>,
    /// True when the contest hides verdicts: `verdict`, `matched` and `diff` say nothing (#105).
    pub result_hidden: bool,
}

/// Removes everything from a dry run that tells whether the answer is right. Errors of running
/// the query itself (syntax, runtime, limits) stay: they are not about correctness.
fn conceal_dry_run(output: &mut VerificationOutput) {
    output.matched = false;
    if matches!(
        output.verdict,
        Verdict::Accepted | Verdict::WrongAnswer | Verdict::PartialAccepted
    ) {
        output.verdict = Verdict::Pending;
        output.message = None;
    }
}

#[derive(Debug, Serialize)]
pub struct ProblemDetailDto {
    pub id: i64,
    pub code: String,
    pub slug: String,
    pub title: String,
    pub environment_slug: String,
    pub is_bank: bool,
    /// Display name of the environment ("Quản lý bán hàng"); the problem list groups by it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment_name: Option<String>,
    pub difficulty: String,
    pub mode: ProblemMode,
    pub statement_md: String,
    pub hint_md: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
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
    /// Signed-in viewer only: has an Accepted submission for this problem.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_solved: Option<bool>,
    /// Signed-in viewer only: has submitted to this problem at least once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_attempted: Option<bool>,
}

impl ProblemDetailDto {
    fn new(p: &ProblemRecord, supported_dialects: Vec<Dialect>, is_bank: bool) -> Self {
        Self {
            id: p.id,
            code: p.code.clone(),
            slug: p.slug.clone(),
            title: p.title.clone(),
            environment_slug: p.environment_slug.clone(),
            is_bank,
            environment_name: None,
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
            tags: crate::tags::canonical_tags(&p.tags),
            starter_queries: p.starter_queries.clone(),
            supported_dialects,
            is_solved: None,
            is_attempted: None,
        }
    }

    fn with_environment_name(mut self, names: &HashMap<String, String>) -> Self {
        self.environment_name = names.get(&self.environment_slug).cloned();
        self
    }

    fn with_viewer_status(mut self, status: Option<&HashMap<i64, bool>>) -> Self {
        if let Some(status) = status {
            let solved = status.get(&self.id).copied();
            self.is_solved = Some(solved == Some(true));
            self.is_attempted = Some(solved.is_some());
        }
        self
    }

    /// During a hidden-result contest the problem carries neither the solved mark nor the
    /// editorial: the fields are absent, whether the viewer's answer was right or not.
    fn conceal_for_exam(mut self, hidden: &HashSet<i64>) -> Self {
        if hidden.contains(&self.id) {
            self.is_solved = None;
            self.editorial_md = None;
        }
        self
    }

    fn redact_editorial_for(mut self, viewer: Option<&AuthUser>) -> Self {
        let can_view_editorial = self.is_solved == Some(true)
            || viewer.is_some_and(|u| matches!(u.role, UserRole::Admin | UserRole::Subadmin));
        if !can_view_editorial {
            self.editorial_md = None;
        }
        self
    }
}

/// Problems to conceal from this viewer, see [`AppState::hidden_problem_ids`].
async fn viewer_hidden_problems(
    state: &AppState,
    viewer: Option<&AuthUser>,
) -> Result<HashSet<i64>, (StatusCode, Json<serde_json::Value>)> {
    match viewer {
        Some(user) => state.hidden_problem_ids(user).await.map_err(database_error),
        None => Ok(HashSet::new()),
    }
}

/// `problem_id -> solved` for the signed-in viewer, `None` for anonymous visitors.
async fn viewer_problem_status(
    state: &AppState,
    viewer: Option<&AuthUser>,
) -> Result<Option<HashMap<i64, bool>>, (StatusCode, Json<serde_json::Value>)> {
    match viewer {
        Some(user) => state
            .user_problem_status(user.id)
            .await
            .map(Some)
            .map_err(database_error),
        None => Ok(None),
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
    OptionalAuthUser(viewer): OptionalAuthUser,
) -> Result<Json<Vec<ProblemDetailDto>>, (StatusCode, Json<serde_json::Value>)> {
    let records = state.visible_problems().await.map_err(database_error)?;
    let dialects = state
        .dialects_by_environment()
        .await
        .map_err(database_error)?;
    let bank_envs = state.bank_environment_ids().await.map_err(database_error)?;
    let status = viewer_problem_status(&state, viewer.as_ref()).await?;
    let env_names = state.environment_names().await.map_err(database_error)?;
    let hidden = viewer_hidden_problems(&state, viewer.as_ref()).await?;
    let list: Vec<ProblemDetailDto> = records
        .iter()
        .map(|p| {
            let supported = dialects.get(&p.environment_id).cloned().unwrap_or_default();
            let is_bank =
                bank_envs.contains(&p.environment_id) || state.is_bank_problem_slug(&p.slug);
            ProblemDetailDto::new(p, supported, is_bank)
                .with_environment_name(&env_names)
                .with_viewer_status(status.as_ref())
                .redact_editorial_for(viewer.as_ref())
                .conceal_for_exam(&hidden)
        })
        .collect();
    Ok(Json(list))
}

/// GET /api/v1/problems/:slug — problem statement and constraints.
pub async fn get_problem(
    State(state): State<AppState>,
    OptionalAuthUser(viewer): OptionalAuthUser,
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

    if !state
        .can_access_problem(&problem, viewer.as_ref(), None)
        .await
        .map_err(database_error)?
    {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "PROBLEM_NOT_FOUND",
                "message": format!("Problem '{slug}' not found.")
            })),
        ));
    }

    let supported = state
        .dialects_for_environment(problem.environment_id)
        .await
        .map_err(database_error)?;
    let bank_envs = state.bank_environment_ids().await.map_err(database_error)?;
    let is_bank =
        bank_envs.contains(&problem.environment_id) || state.is_bank_problem_slug(&problem.slug);
    let status = viewer_problem_status(&state, viewer.as_ref()).await?;
    let hidden = viewer_hidden_problems(&state, viewer.as_ref()).await?;
    Ok(Json(
        ProblemDetailDto::new(&problem, supported, is_bank)
            .with_viewer_status(status.as_ref())
            .redact_editorial_for(viewer.as_ref())
            .conceal_for_exam(&hidden),
    ))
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
) -> Result<(String, fulgor_core::DatasetSpec), fulgor_core::FulgorError> {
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
                .await?;
            return Ok((ds.dataset_name.clone(), spec));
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
        .await?;
    Ok(("Public Test #1".to_string(), spec))
}

/// POST /api/v1/problems/:slug/run — dry-run query against the public dataset.
#[allow(clippy::result_large_err)]
pub async fn run_query(
    State(state): State<AppState>,
    auth_user: AuthUser,
    headers: HeaderMap,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    Path(slug): Path<String>,
    Json(payload): Json<RunQueryRequest>,
) -> Result<Json<DryRunResponse>, Response> {
    if payload.source_code.len() > crate::routes::submissions::MAX_SOURCE_CODE_BYTES {
        return Err(source_too_large_error().into_response());
    }

    let client_ip = extract_trusted_client_ip(&headers, connect_info.map(|c| c.0));
    let actor_key = format!("user:{}", auth_user.id);
    match state
        .rate_limiter
        .check_dry_run(&actor_key, client_ip.as_deref())
    {
        RateLimitVerdict::UserThrottled { retry_after_secs }
        | RateLimitVerdict::SubnetThrottled { retry_after_secs } => {
            return Err(json_err(
                StatusCode::TOO_MANY_REQUESTS,
                serde_json::json!({
                    "error_code": "DRY_RUN_RATE_LIMIT_EXCEEDED",
                    "message": format!("Dry-run rate limit exceeded. Retry in {retry_after_secs}s."),
                    "retry_after_secs": retry_after_secs,
                }),
            ));
        }
        RateLimitVerdict::Allowed | RateLimitVerdict::ActiveJudgingInProgress => {}
    }
    let dialect = payload.dialect.parse::<Dialect>().map_err(|e| {
        json_err(
            StatusCode::BAD_REQUEST,
            serde_json::json!({
                "error_code": "INVALID_DIALECT",
                "message": e.to_string()
            }),
        )
    })?;

    if dialect == Dialect::Mysql {
        return Err(json_err(
            StatusCode::BAD_REQUEST,
            serde_json::json!({
                "error_code": "DIALECT_NOT_SUPPORTED",
                "message": "MySQL is not enabled on this platform. Please use SQLite, PostgreSQL, or MSSQL."
            }),
        ));
    }

    let mssql_connection = if dialect == Dialect::Mssql {
        if !crate::mssql_judge_enabled() {
            return Err(json_err(
                StatusCode::SERVICE_UNAVAILABLE,
                serde_json::json!({
                    "error_code": "MSSQL_JUDGE_DISABLED",
                    "message": "Azure SQL judging is disabled."
                }),
            ));
        }
        let connection_string = std::env::var("MSSQL_CONNECTION_STRING").map_err(|_| {
            json_err(
                StatusCode::SERVICE_UNAVAILABLE,
                serde_json::json!({
                    "error_code": "MSSQL_SANDBOX_NOT_CONFIGURED",
                    "message": "Azure SQL sandbox connection is not configured."
                }),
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
            json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e }),
            )
        })?
        .ok_or_else(|| {
            json_err(
                StatusCode::NOT_FOUND,
                serde_json::json!({
                    "error_code": "PROBLEM_NOT_FOUND",
                    "message": format!("Problem '{slug}' not found.")
                }),
            )
        })?;
    let can_access = state
        .can_access_problem(&problem_record, Some(&auth_user), None)
        .await
        .map_err(|e| {
            json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e }),
            )
        })?;
    if !can_access {
        return Err(json_err(
            StatusCode::NOT_FOUND,
            serde_json::json!({
                "error_code": "PROBLEM_NOT_FOUND",
                "message": format!("Problem '{slug}' not found.")
            }),
        ));
    }
    let locked = state
        .locked_for_exam(&auth_user, problem_record.id, payload.contest_id)
        .await
        .map_err(|e| {
            json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e }),
            )
        })?;
    if locked {
        return Err(json_err(
            StatusCode::FORBIDDEN,
            serde_json::json!({
                "error_code": "PROBLEM_LOCKED_FOR_EXAM",
                "message": "Đề này đang nằm trong một kỳ thi đang diễn ra. Nếu bạn dự thi, hãy làm trong trang kỳ thi; luyện tập mở lại khi kỳ thi kết thúc."
            }),
        ));
    }
    ensure_dialect_available(&state, &problem_record, dialect)
        .await
        .map_err(IntoResponse::into_response)?;

    let problem_spec = problem_record.to_problem_spec();
    let namespace = new_sandbox_namespace();
    let (ds_name, dataset) =
        resolve_public_dataset(&state, &problem_record, &problem_spec, dialect, &namespace)
            .await
            .map_err(|err| {
                tracing::warn!(
                    "Failed to generate reference for problem {}: {err}",
                    problem_spec.id
                );
                json_err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    serde_json::json!({
                        "error_code": "REFERENCE_SOLUTION_ERROR",
                        "message": "This problem is unavailable. Please contact your instructor."
                    }),
                )
            })?;

    let expected_cols = dataset.expected_columns.clone();
    let expected_preview = dataset.expected_preview.clone().unwrap_or_default();
    let expected_total_rows = dataset.expected_row_count;

    let (verified_sql, _) =
        verify_and_rewrite(&payload.source_code, &problem_spec, dialect, &namespace).map_err(
            |e| {
                json_err(
                    StatusCode::BAD_REQUEST,
                    serde_json::json!({
                        "error_code": "AST_VALIDATION_ERROR",
                        "message": e.to_string()
                    }),
                )
            },
        )?;

    let run_started = Instant::now();
    let output = if let Some(connection_string) = mssql_connection {
        let permit = state
            .sandbox_gate
            .acquire(SandboxKind::DryRun, None)
            .await
            .map_err(gate_rejection_response)?;
        let waited_ms = permit.waited_ms();
        let res = if let Some(pool) = state.endpoints.mssql.as_ref().and_then(|e| e.pool.as_ref()) {
            let out = fulgor_judge::sandbox::mssql::run_mssql_sandbox_pooled(
                verified_sql,
                problem_spec.clone(),
                dataset,
                pool,
            )
            .await
            .map_err(|e| {
                json_err(
                    StatusCode::SERVICE_UNAVAILABLE,
                    serde_json::json!({
                        "error_code": "MSSQL_EXECUTION_FAILED",
                        "message": e.to_string()
                    }),
                )
            })?;
            let ps = pool.state();
            let snap = state.sandbox_gate.snapshot();
            tracing::info!(
                target: "sqljudge::dry_run",
                dialect = "mssql",
                pooled = true,
                gate_wait_ms = waited_ms,
                gate_depth = snap.waiting,
                pool_size = ps.size,
                pool_idle = ps.idle,
                pool_in_use = ps.in_use,
                run_total_ms = u64::try_from(run_started.elapsed().as_millis()).unwrap_or(u64::MAX),
                "dry-run completed"
            );
            out
        } else {
            let out = fulgor_judge::sandbox::mssql::run_mssql_sandbox(
                verified_sql,
                problem_spec.clone(),
                dataset,
                &connection_string,
            )
            .await
            .map_err(|e| {
                json_err(
                    StatusCode::SERVICE_UNAVAILABLE,
                    serde_json::json!({
                        "error_code": "MSSQL_EXECUTION_FAILED",
                        "message": e.to_string()
                    }),
                )
            })?;
            let snap = state.sandbox_gate.snapshot();
            tracing::info!(
                target: "sqljudge::dry_run",
                dialect = "mssql",
                pooled = false,
                gate_wait_ms = waited_ms,
                gate_depth = snap.waiting,
                run_total_ms = u64::try_from(run_started.elapsed().as_millis()).unwrap_or(u64::MAX),
                "dry-run completed"
            );
            out
        };
        res
    } else {
        execute_sandbox(
            verified_sql,
            problem_spec.clone(),
            dataset,
            &state.endpoints,
        )
        .await
        .map_err(|e| {
            json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                serde_json::json!({
                    "error_code": "EXECUTION_ERROR",
                    "message": e.to_string()
                }),
            )
        })?
    };

    // A contest that hides verdicts must not let a dry run reveal them (#105). A lookup that
    // fails hides the result rather than leaking it.
    let result_hidden = match payload.contest_id {
        Some(contest_id) => {
            match crate::routes::contests::load_contest_by_id(&state, contest_id).await {
                Ok(Some(contest)) => crate::routes::contests::verdicts_hidden_from(
                    &contest,
                    Some(&auth_user),
                    chrono::Utc::now(),
                ),
                Ok(None) => false,
                Err(_) => true,
            }
        }
        None => false,
    };
    let mut output = output;
    let diff = if result_hidden {
        conceal_dry_run(&mut output);
        None
    } else {
        Some(build_result_set_diff(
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
        ))
    };

    Ok(Json(DryRunResponse {
        output,
        diff,
        result_hidden,
    }))
}

/// POST /api/v1/admin/sandboxes/:slug/run — internal Azure SQL dry run.
#[allow(clippy::result_large_err)]
pub async fn run_mssql_query(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path(slug): Path<String>,
    Json(payload): Json<RunQueryRequest>,
) -> Result<Json<DryRunResponse>, Response> {
    if payload.source_code.len() > crate::routes::submissions::MAX_SOURCE_CODE_BYTES {
        return Err(source_too_large_error().into_response());
    }

    if !crate::mssql_judge_enabled() {
        return Err(json_err(
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::json!({
                "error_code": "MSSQL_JUDGE_DISABLED",
                "message": "Internal Azure SQL judging is disabled."
            }),
        ));
    }

    let connection_string = std::env::var("MSSQL_CONNECTION_STRING").map_err(|_| {
        json_err(
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::json!({
                "error_code": "MSSQL_SANDBOX_NOT_CONFIGURED",
                "message": "Azure SQL sandbox connection is not configured."
            }),
        )
    })?;

    let dialect = payload.dialect.parse::<Dialect>().map_err(|e| {
        json_err(
            StatusCode::BAD_REQUEST,
            serde_json::json!({
                "error_code": "INVALID_DIALECT",
                "message": e.to_string()
            }),
        )
    })?;
    if dialect != Dialect::Mssql {
        return Err(json_err(
            StatusCode::BAD_REQUEST,
            serde_json::json!({
                "error_code": "MSSQL_DIALECT_REQUIRED",
                "message": "This internal sandbox endpoint accepts MSSQL only."
            }),
        ));
    }

    let record = state
        .load_problem_by_slug(&slug)
        .await
        .map_err(|e| {
            json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e }),
            )
        })?
        .ok_or_else(|| {
            json_err(
                StatusCode::NOT_FOUND,
                serde_json::json!({
                    "error_code": "PROBLEM_NOT_FOUND",
                    "message": format!("Problem '{slug}' not found.")
                }),
            )
        })?;
    ensure_dialect_available(&state, &record, Dialect::Mssql)
        .await
        .map_err(IntoResponse::into_response)?;

    let problem = record.to_problem_spec();
    let namespace = new_sandbox_namespace();
    let (ds_name, dataset) =
        resolve_public_dataset(&state, &record, &problem, Dialect::Mssql, &namespace)
            .await
            .map_err(|err| {
                tracing::warn!(
                    "Failed to generate reference for problem {}: {err}",
                    problem.id
                );
                json_err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    serde_json::json!({
                        "error_code": "REFERENCE_SOLUTION_ERROR",
                        "message": "This problem is unavailable. Please contact your instructor."
                    }),
                )
            })?;

    let expected_cols = dataset.expected_columns.clone();
    let expected_preview = dataset.expected_preview.clone().unwrap_or_default();
    let expected_total_rows = dataset.expected_row_count;

    let (verified_sql, _) =
        verify_and_rewrite(&payload.source_code, &problem, Dialect::Mssql, &namespace).map_err(
            |error| {
                json_err(
                    StatusCode::BAD_REQUEST,
                    serde_json::json!({
                        "error_code": "AST_VALIDATION_ERROR",
                        "message": error.to_string()
                    }),
                )
            },
        )?;
    let _permit = state
        .sandbox_gate
        .acquire(SandboxKind::DryRun, None)
        .await
        .map_err(gate_rejection_response)?;
    let output = if let Some(pool) = state.endpoints.mssql.as_ref().and_then(|e| e.pool.as_ref()) {
        fulgor_judge::sandbox::mssql::run_mssql_sandbox_pooled(
            verified_sql,
            problem.clone(),
            dataset,
            pool,
        )
        .await
    } else {
        fulgor_judge::sandbox::mssql::run_mssql_sandbox(
            verified_sql,
            problem.clone(),
            dataset,
            &connection_string,
        )
        .await
    }
    .map_err(|error| {
        json_err(
            StatusCode::SERVICE_UNAVAILABLE,
            serde_json::json!({
                "error_code": "MSSQL_EXECUTION_FAILED",
                "message": error.to_string()
            }),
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

    Ok(Json(DryRunResponse {
        output,
        diff,
        result_hidden: false,
    }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    #[tokio::test]
    async fn gate_rejection_queue_full_sets_429_and_retry_after_header() {
        let res = gate_rejection_response(GateRejection::QueueFull {
            queue_depth: 40,
            retry_after_secs: 4,
        });
        assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            res.headers()
                .get(header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok()),
            Some("4")
        );
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error_code"], "SANDBOX_QUEUE_FULL");
        assert_eq!(json["queue_depth"], 40);
        assert_eq!(json["retry_after_secs"], 4);
    }

    #[tokio::test]
    async fn gate_rejection_wait_timeout_sets_429_and_retry_after_header() {
        let res = gate_rejection_response(GateRejection::WaitTimeout {
            waited_ms: 30_000,
            retry_after_secs: 6,
        });
        assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            res.headers()
                .get(header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok()),
            Some("6")
        );
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error_code"], "SANDBOX_WAIT_TIMEOUT");
        assert_eq!(json["waited_ms"], 30_000);
        assert_eq!(json["retry_after_secs"], 6);
    }
}

#[cfg(test)]
mod conceal_tests {
    use super::conceal_dry_run;
    use fulgor_core::{Verdict, VerificationOutput};

    #[test]
    fn dry_run_in_a_hidden_verdict_contest_does_not_say_right_or_wrong() {
        for mut output in [
            VerificationOutput::accepted(2, vec!["a".into()], None, 3),
            VerificationOutput::wrong_answer(2, vec!["a".into()], None, 3, Some("Sai cột".into())),
        ] {
            conceal_dry_run(&mut output);
            assert_eq!(output.verdict, Verdict::Pending);
            assert!(!output.matched);
            assert!(output.message.is_none());
            // The student's own result rows stay.
            assert_eq!(output.actual_row_count, 2);
            assert_eq!(output.actual_columns, vec!["a".to_string()]);
        }
    }
}
